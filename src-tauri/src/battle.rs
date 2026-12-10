//! 对局中的战况：定时读游戏顶部的计分 HUD，算出击杀差、占点分走势和提示，发给悬浮窗。
//!
//! 游戏日志里没有实时比分，回放要赛后才有，所以对局中只能看画面。这里只向系统要游戏窗口的
//! 画面（与截图工具相同），不读写游戏进程。HUD 不在画面上时什么都不发，悬浮窗照常显示胜率；
//! 比赛进行中 HUD 被单位卡片或菜单挡住时，按规则把上一次读数往后推算，并标明是推算值。

pub mod hud;
pub mod model;

use std::time::{Duration, Instant};

use bax_core::{Connection, MatchId, Phase};
use tauri::{AppHandle, Emitter, Manager};

pub use model::BattleStatus;

/// 战况事件：载荷是 [`BattleStatus`]，HUD 消失后发一次 `null`。前端的对应定义在 `src/shared/battle.ts`。
pub const BATTLE_EVENT: &str = "bax://battle";
/// 界面设置里的开关：`{"enabled": false}` 时不读画面。
pub const SETTINGS_KEY: &str = "ui.battle";

/// 读到 HUD 时每秒两次：占点分每秒变一次，击杀值的每次跳变要尽量分开看（空军计时靠它认飞机）。
const ACTIVE_POLL: Duration = Duration::from_millis(500);
/// 没读到时放慢，游戏在菜单里或没开时几乎不占资源。
const IDLE_POLL: Duration = Duration::from_secs(3);
/// 连续这么多次读不到才算 HUD 消失：切换镜头、弹出菜单时会短暂读不到。
const MISSES_BEFORE_CLEAR: u32 = 12;
/// 比赛确实在进行时，HUD 被单位卡片、菜单挡住也继续显示，数值按规则推算；最多推算这么久。
const HOLD_LIMIT: Duration = Duration::from_secs(300);
/// 读不到的头几秒不动画面，之后才换成推算值并标出来。
const ESTIMATE_AFTER_MISSES: u32 = 4;

/// 某次截图本身明显阻塞后给游戏留出恢复时间。OCR 的计算时间不计入。
#[cfg(any(windows, test))]
fn capture_backoff(elapsed: Duration) -> Duration {
    if elapsed >= Duration::from_secs(1) {
        Duration::from_secs(30)
    } else {
        Duration::ZERO
    }
}

/// 截一次游戏画面，读计分 HUD。启用己方战机冷却且比赛进行中时截整个客户区，交给空军计时识别战机；
/// 其余时候只截顶部一条。
#[cfg(windows)]
fn read_once(
    app: &AppHandle,
    capture: &mut crate::win32::GameCapture,
    whole: bool,
    next_capture: &mut Instant,
) -> Option<model::Reading> {
    let rows = if whole {
        hud::BASE_HEIGHT
    } else {
        hud::BASE_ROWS
    };
    let started = Instant::now();
    let shot = match capture.read(rows) {
        Ok(shot) => shot,
        Err(err) => {
            capture.reset();
            *next_capture = Instant::now() + Duration::from_secs(30);
            tracing::warn!(error = %format!("{err:#}"), "Windows 窗口采集不可用，30 秒后重试");
            return None;
        }
    };
    let elapsed = started.elapsed();
    let pause = capture_backoff(elapsed);
    // 冷启动 D3D 设备可能较慢，且首帧尚未到达；此时拆掉新会话会导致一直收不到首帧。
    if shot.is_some() && !pause.is_zero() {
        capture.reset();
        *next_capture = Instant::now() + pause;
        tracing::warn!(
            elapsed_ms = elapsed.as_millis(),
            whole,
            pause_secs = pause.as_secs(),
            "游戏窗口截图耗时过长，暂停采集"
        );
    }
    let shot = shot?;
    let top = ((hud::BASE_ROWS * shot.client_height as f32 / hud::BASE_HEIGHT).ceil() as usize)
        .min(shot.height);
    if whole && shot.height == shot.client_height as usize {
        crate::air::observe_frame(
            app,
            &crate::air::screen::Frame {
                width: shot.width,
                height: shot.height,
                bgra: &shot.bgra,
            },
        );
    }
    hud::read(&hud::Strip {
        width: shot.width,
        height: top,
        bgra: shot.bgra.get(..shot.width * top * 4)?,
        center_x: shot.width as f32 / 2.0,
        scale: shot.client_height as f32 / hud::BASE_HEIGHT,
    })
}

#[cfg(not(windows))]
fn read_once(
    _app: &AppHandle,
    _whole: bool,
    _next_capture: &mut Instant,
) -> Option<model::Reading> {
    None
}

pub const WINDOW_CAPTURE_AVAILABLE: bool = cfg!(feature = "legacy-window-capture");

pub fn enabled(ui: &std::collections::BTreeMap<String, serde_json::Value>) -> bool {
    WINDOW_CAPTURE_AVAILABLE
        && ui
            .get(SETTINGS_KEY)
            .and_then(|value| value.get("enabled"))
            .and_then(|value| value.as_bool())
            != Some(false)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Capture {
    Disabled,
    Idle,
    Live(MatchId),
    Replay(MatchId),
}

/// 进入部署、对局或游戏回放后才启动窗口采集。
fn capture_mode(
    enabled: bool,
    historical_file: bool,
    replay: Option<MatchId>,
    current: Option<(MatchId, Connection, Phase)>,
) -> Capture {
    if !enabled {
        Capture::Disabled
    } else if historical_file {
        Capture::Idle
    } else if let Some(id) = replay {
        Capture::Replay(id)
    } else if let Some((id, Connection::Connected, Phase::Deployment | Phase::InBattle)) = current {
        Capture::Live(id)
    } else {
        Capture::Idle
    }
}

/// 启动后台线程。读画面是阻塞调用，放在独立线程里，不占异步运行时。
pub fn start(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("bax-battle".into())
        .spawn(move || {
            // 已经发给悬浮窗的读数和读到它的时刻，以及一次还没被认可的突变。
            let mut shown: Option<(model::Reading, Instant)> = None;
            let mut last_mode = None;
            #[cfg(windows)]
            let mut capture = crate::win32::GameCapture::default();
            let mut next_capture = Instant::now();
            let mut doubted: Option<model::Reading> = None;
            let (mut misses, mut reads, mut rejected, mut estimated) = (0u32, 0u64, 0u64, 0u64);
            loop {
                std::thread::sleep(if shown.is_some() {
                    ACTIVE_POLL
                } else {
                    IDLE_POLL
                });
                let state = app.state::<crate::app::AppState>();
                let snapshot = state.engine.snapshot();
                let mode = capture_mode(
                    enabled(&snapshot.ui),
                    snapshot.log.selected_file.is_some(),
                    snapshot.replay.as_ref().map(|r| r.match_id),
                    snapshot
                        .current
                        .as_ref()
                        .map(|m| (m.match_id, m.connection, m.phase)),
                );
                if last_mode != Some(mode) {
                    #[cfg(windows)]
                    capture.reset();
                    if shown.take().is_some() {
                        let _ = app.emit(BATTLE_EVENT, Option::<&BattleStatus>::None);
                        crate::overlay::sync_top_hud_cover(&app, false);
                    }
                    doubted = None;
                    (misses, reads, rejected, estimated) = (0, 0, 0, 0);
                    match mode {
                        Capture::Disabled => tracing::info!("设置已关闭游戏画面采集"),
                        Capture::Idle => tracing::info!("等待对局就绪，暂停游戏画面采集"),
                        Capture::Live(id) => tracing::info!(match_id = id.0, "开始采集对局画面"),
                        Capture::Replay(id) => {
                            tracing::info!(match_id = id.0, "开始采集游戏回放画面")
                        }
                    }
                    last_mode = Some(mode);
                }
                if matches!(mode, Capture::Disabled | Capture::Idle) {
                    continue;
                }
                let live = matches!(mode, Capture::Live(_));
                let track_friendly_air = live && crate::overlay::friendly_air_timers(&snapshot.ui);
                let reading = if Instant::now() >= next_capture {
                    read_once(
                        &app,
                        #[cfg(windows)]
                        &mut capture,
                        track_friendly_air && shown.is_some(),
                        &mut next_capture,
                    )
                } else {
                    None
                };
                let Some(reading) = reading else {
                    if let Some((last, at)) = shown {
                        misses += 1;
                        let hold = live && at.elapsed() < HOLD_LIMIT;
                        if !hold && misses >= MISSES_BEFORE_CLEAR {
                            tracing::info!(
                                reads,
                                rejected,
                                estimated,
                                "计分 HUD 不在画面上，停止显示战况"
                            );
                            let _ = app.emit(BATTLE_EVENT, Option::<&BattleStatus>::None);
                            crate::overlay::sync_top_hud_cover(&app, false);
                            (shown, doubted) = (None, None);
                            (misses, reads, rejected, estimated) = (0, 0, 0, 0);
                        } else if hold && misses >= ESTIMATE_AFTER_MISSES {
                            if misses == ESTIMATE_AFTER_MISSES {
                                tracing::info!("计分 HUD 被挡住，按规则推算战况");
                            }
                            let secs = at.elapsed().as_secs() as u32;
                            let mut status = model::status(model::advance(last, secs));
                            status.stale_secs = secs.max(1);
                            estimated += 1;
                            let _ = app.emit(BATTLE_EVENT, Some(&status));
                        }
                    }
                    continue;
                };
                misses = 0;
                reads += 1;
                // 与上一次接不上的读数先存疑；下一次读数接得上它，说明画面确实跳了（例如拖动回放）。
                // HUD 被挡了一阵之后，拿按规则推算到现在的读数来比。
                let accepted = match (&shown, &doubted) {
                    (None, _) => true,
                    (Some((previous, at)), _)
                        if model::follows(previous, &reading)
                            || model::follows(
                                &model::advance(*previous, at.elapsed().as_secs() as u32),
                                &reading,
                            ) =>
                    {
                        true
                    }
                    (_, Some(earlier)) if model::follows(earlier, &reading) => true,
                    _ => false,
                };
                if !accepted {
                    rejected += 1;
                    tracing::debug!(?reading, "读数与上一次接不上，暂不采用");
                    doubted = Some(reading);
                    continue;
                }
                doubted = None;
                if track_friendly_air && let Some((previous, _)) = &shown {
                    crate::air::observe(&app, previous, &reading);
                }
                crate::overlay::sync_top_hud_cover(&app, true);
                let was_estimating = shown.is_some_and(|(_, at)| at.elapsed() >= ACTIVE_POLL * 2);
                if shown.is_some_and(|(last, _)| last == reading) && !was_estimating {
                    shown = Some((reading, Instant::now()));
                    continue;
                }
                if shown.is_none() {
                    tracing::info!(remaining = reading.remaining, "读到计分 HUD，开始显示战况");
                }
                let _ = app.emit(BATTLE_EVENT, Some(&model::status(reading)));
                shown = Some((reading, Instant::now()));
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "无法启动战况线程");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "legacy-window-capture"))]
    #[test]
    fn saved_preferences_cannot_restart_paused_capture() {
        let settings = std::collections::BTreeMap::from([(
            SETTINGS_KEY.into(),
            serde_json::json!({"enabled":true}),
        )]);
        assert!(!enabled(&settings));
        assert_eq!(
            capture_mode(enabled(&settings), false, Some(MatchId(7)), None),
            Capture::Disabled
        );
    }

    #[test]
    fn slow_capture_backs_off_without_changing_the_normal_poll_rate() {
        assert_eq!(capture_backoff(Duration::from_millis(999)), Duration::ZERO);
        assert_eq!(
            capture_backoff(Duration::from_secs(1)),
            Duration::from_secs(30)
        );
    }

    #[test]
    fn capture_requires_a_ready_live_match_or_game_replay() {
        let id = MatchId(42);
        let mode =
            |connection, phase| capture_mode(true, false, None, Some((id, connection, phase)));
        for phase in [Phase::WaitingRoom, Phase::Loading, Phase::Ended] {
            assert_eq!(mode(Connection::Connected, phase), Capture::Idle);
        }
        for phase in [Phase::Deployment, Phase::InBattle] {
            assert_eq!(mode(Connection::Connected, phase), Capture::Live(id));
            for connection in [Connection::Disconnected, Connection::Reconnecting] {
                assert_eq!(mode(connection, phase), Capture::Idle);
            }
        }
        assert_eq!(capture_mode(true, false, None, None), Capture::Idle);
        let live = Some((MatchId(1), Connection::Connected, Phase::InBattle));
        assert_eq!(
            capture_mode(true, false, Some(id), live),
            Capture::Replay(id)
        );
        assert_eq!(
            capture_mode(false, false, Some(id), live),
            Capture::Disabled
        );
        assert_eq!(capture_mode(true, true, Some(id), live), Capture::Idle);
    }
}
