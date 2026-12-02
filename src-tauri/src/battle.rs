//! 对局中的战况：定时读游戏顶部的计分 HUD，算出击杀差、占点分走势和提示，发给悬浮窗。
//!
//! 游戏日志里没有实时比分，回放要赛后才有，所以对局中只能看画面。这里只向系统要游戏窗口的
//! 画面（与截图工具相同），不读写游戏进程。HUD 不在画面上时什么都不发，悬浮窗照常显示胜率。

pub mod hud;
pub mod model;

use std::time::Duration;

use tauri::{AppHandle, Emitter};

pub use model::BattleStatus;

/// 战况事件：载荷是 [`BattleStatus`]，HUD 消失后发一次 `null`。前端的对应定义在 `src/shared/battle.ts`。
pub const BATTLE_EVENT: &str = "bax://battle";
/// 界面设置里的开关：`{"enabled": false}` 时不读画面。
pub const SETTINGS_KEY: &str = "ui.battle";

/// 读到 HUD 时每秒一次（占点分每秒变一次）。
const ACTIVE_POLL: Duration = Duration::from_secs(1);
/// 没读到时放慢，游戏在菜单里或没开时几乎不占资源。
const IDLE_POLL: Duration = Duration::from_secs(3);
/// 连续这么多次读不到才算 HUD 消失：切换镜头、弹出菜单时会短暂读不到。
const MISSES_BEFORE_CLEAR: u32 = 6;

#[cfg(windows)]
fn read_once() -> Option<model::Reading> {
    let strip = crate::win32::capture_game_top(hud::BASE_ROWS)?;
    hud::read(&hud::Strip {
        width: strip.width,
        height: strip.height,
        bgra: &strip.bgra,
        center_x: strip.width as f32 / 2.0,
        scale: strip.client_height as f32 / hud::BASE_HEIGHT,
    })
}

#[cfg(not(windows))]
fn read_once() -> Option<model::Reading> {
    None
}

fn enabled(app: &AppHandle) -> bool {
    use tauri::Manager;
    app.try_state::<crate::app::AppState>()
        .map(|state| {
            state
                .engine
                .snapshot()
                .ui
                .get(SETTINGS_KEY)
                .and_then(|value| value.get("enabled"))
                .and_then(|value| value.as_bool())
                != Some(false)
        })
        .unwrap_or(true)
}

/// 启动后台线程。读画面是阻塞调用，放在独立线程里，不占异步运行时。
pub fn start(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("bax-battle".into())
        .spawn(move || {
            // 已经发给悬浮窗的读数，以及一次还没被认可的突变。
            let mut shown: Option<model::Reading> = None;
            let mut doubted: Option<model::Reading> = None;
            let (mut misses, mut reads, mut rejected) = (0u32, 0u64, 0u64);
            loop {
                std::thread::sleep(if shown.is_some() {
                    ACTIVE_POLL
                } else {
                    IDLE_POLL
                });
                let reading = if enabled(&app) { read_once() } else { None };
                let Some(reading) = reading else {
                    if shown.is_some() {
                        misses += 1;
                        if misses >= MISSES_BEFORE_CLEAR {
                            tracing::info!(reads, rejected, "计分 HUD 不在画面上，停止显示战况");
                            let _ = app.emit(BATTLE_EVENT, Option::<&BattleStatus>::None);
                            (shown, doubted) = (None, None);
                            (misses, reads, rejected) = (0, 0, 0);
                        }
                    }
                    continue;
                };
                misses = 0;
                reads += 1;
                // 与上一次接不上的读数先存疑；下一次读数接得上它，说明画面确实跳了（例如拖动回放）。
                let accepted = match (&shown, &doubted) {
                    (None, _) => true,
                    (Some(previous), _) if model::follows(previous, &reading) => true,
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
                if shown.as_ref() == Some(&reading) {
                    continue;
                }
                if shown.is_none() {
                    tracing::info!(remaining = reading.remaining, "读到计分 HUD，开始显示战况");
                }
                let _ = app.emit(BATTLE_EVENT, Some(&model::status(reading)));
                shown = Some(reading);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "无法启动战况线程");
    }
}
