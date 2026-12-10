//! 空军计时：从己方卡组和窗口采集识别己方战机冷却。

pub mod deck;
pub mod model;
pub mod screen;
pub mod tracker;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::battle::model::Reading;
use tracker::Tracker;

pub const AIR_EVENT: &str = "bax://air";
const POLL: Duration = Duration::from_secs(1);
const GLYPH_CACHE_FILE: &str = "air-glyphs.json";
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AirStatus {
    pub game_version: String,
    pub deck: Option<String>,
    pub own: Vec<tracker::Card>,
    pub names_known: bool,
}

#[derive(Debug, Default)]
struct Inner {
    tracker: Tracker,
    deck: Option<String>,
    names: screen::NameBook,
    glyph_cache: BTreeMap<i64, Vec<screen::Glyphs>>,
    glyph_cache_path: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct AirState(Mutex<Inner>);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn load_glyph_cache(path: &Path) -> BTreeMap<i64, Vec<screen::Glyphs>> {
    let Ok(bytes) = std::fs::read(path) else {
        return BTreeMap::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn save_glyph_cache(path: &Path, cache: &BTreeMap<i64, Vec<screen::Glyphs>>) {
    if let Ok(json) = serde_json::to_vec(cache) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

impl AirState {
    pub fn status(&self) -> AirStatus {
        let Ok(inner) = self.0.lock() else {
            return AirStatus::default();
        };
        AirStatus {
            game_version: model::game_version().to_owned(),
            deck: inner.deck.clone(),
            own: inner.tracker.view(),
            names_known: !inner.names.is_empty(),
        }
    }

    fn with<T>(&self, change: impl FnOnce(&mut Inner) -> T) -> Option<T> {
        self.0.lock().ok().map(|mut inner| change(&mut inner))
    }
}

fn publish(app: &AppHandle) {
    if let Some(state) = app.try_state::<AirState>() {
        let _ = app.emit(AIR_EVENT, &state.status());
    }
}

pub fn observe(app: &AppHandle, previous: &Reading, next: &Reading) {
    let phase = |remaining: u32| remaining.saturating_sub(1) / crate::battle::model::PHASE_SECS;
    if phase(previous.remaining) != phase(next.remaining) {
        return;
    }
    let losses = next.enemy.destroyed - previous.enemy.destroyed;
    if losses > 0
        && app
            .try_state::<AirState>()
            .and_then(|s| s.with(|i| i.tracker.own_destroyed(losses, now_ms())))
            == Some(true)
    {
        publish(app);
    }
}

pub fn observe_frame(app: &AppHandle, frame: &screen::Frame<'_>) {
    let Some(state) = app.try_state::<AirState>() else {
        return;
    };
    let tab = screen::fighter_tab(frame);
    let planes = screen::airborne(frame);
    let now = now_ms();
    let mut cache_to_save: Option<(PathBuf, BTreeMap<i64, Vec<screen::Glyphs>>)> = None;

    let outcome = state.with(|inner| {
        let cards = inner.tracker.cards();
        if cards == 0 {
            return Some((false, false, Vec::new(), false));
        }
        let mut learned = false;
        let mut calibrated = false;
        if let Some(tab) = tab {
            let names: Vec<Option<screen::Glyphs>> = tab.iter().map(|c| c.name.clone()).collect();
            let first = inner.names.is_empty();
            let newly_learned = inner.names.learn(names, cards);
            learned = newly_learned && first;
            if newly_learned {
                let unit_ids = inner.tracker.unit_ids();
                if inner.names.export_to(&unit_ids, &mut inner.glyph_cache)
                    && let Some(path) = &inner.glyph_cache_path
                {
                    cache_to_save = Some((path.clone(), inner.glyph_cache.clone()));
                }
            }
            calibrated = inner.tracker.calibrate_from_tab(&tab, now);
        }
        if inner.names.is_empty() {
            return Some((learned, calibrated, Vec::new(), false));
        }
        let seen: Vec<tracker::Sighted> = planes
            .iter()
            .map(|plane| tracker::Sighted {
                card: inner.names.identify(&plane.name),
                hp: plane.hp,
                returning: plane.returning,
            })
            .collect();
        let before: u32 = inner.tracker.view().iter().map(|c| c.airborne).sum();
        let left = inner.tracker.observe_air(&seen, now);
        let after: u32 = inner.tracker.view().iter().map(|c| c.airborne).sum();
        Some((learned, calibrated, left, before != after))
    });

    if let Some((path, cache)) = cache_to_save {
        save_glyph_cache(&path, &cache);
    }

    let Some(Some((learned, calibrated, left, airborne_changed))) = outcome else {
        return;
    };
    if learned {
        tracing::info!("从战机页签学到机名字形并已缓存");
    }
    if calibrated {
        tracing::debug!("已根据战机页签饼图/可用状态校准己方冷却");
    }
    for departure in &left {
        tracing::info!(
            card = departure.card,
            reason = ?departure.reason,
            lost_hp = departure.lost_hp,
            airborne_secs = departure.airborne_ms / 1000,
            was_returning = departure.was_returning,
            "己方战机离场，已自动计时"
        );
    }
    if learned || calibrated || airborne_changed || !left.is_empty() {
        publish(app);
    }
}

pub fn own_planes(cards: &[deck::Card]) -> Vec<(model::Loadout, u32)> {
    cards
        .iter()
        .filter_map(|card| Some((model::loadout(card.unit_id, &card.option_ids)?, card.count)))
        .collect()
}

struct MatchContext {
    key: String,
    deck: Option<String>,
}
fn current_match(snapshot: &bax_engine::Snapshot) -> Option<MatchContext> {
    let current = snapshot.current.as_ref()?;
    if snapshot.log.selected_file.is_some()
        || snapshot.replay.is_some()
        || current.connection != bax_core::Connection::Connected
        || current.phase == bax_core::Phase::Ended
    {
        return None;
    }
    Some(MatchContext {
        key: format!(
            "{}:{}",
            current.match_id.0,
            current.discovered_at.as_millis()
        ),
        deck: current.deck.clone(),
    })
}

fn data_dir_of(app: &AppHandle) -> Option<PathBuf> {
    app.try_state::<crate::app::AppState>()
        .map(|s| s.status().data_dir)
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(bax_engine::default_data_dir)
}

fn restore_glyph_cache(state: &AirState, data_dir: &Path) {
    let cache_path = data_dir.join(GLYPH_CACHE_FILE);
    let cache = load_glyph_cache(&cache_path);
    let cached_units = cache.len();
    state.with(|inner| {
        inner.glyph_cache = cache;
        inner.glyph_cache_path = Some(cache_path);
    });
    if cached_units > 0 {
        tracing::info!(cached_units, "已加载持久化机名字形缓存");
    }
}

pub fn start(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("bax-air".into())
        .spawn(move || {
            let data_dir = data_dir_of(&app);
            let mut active = false;
            let mut deck_seen: Option<(Option<String>, Option<SystemTime>)> = None;
            let mut ready_checked = now_ms();

            loop {
                std::thread::sleep(POLL);
                let Some(state) = app.try_state::<AirState>() else {
                    continue;
                };
                let snapshot = app.state::<crate::app::AppState>().engine.snapshot();
                if !crate::battle::enabled(&snapshot.ui)
                    || !crate::overlay::friendly_air_timers(&snapshot.ui)
                {
                    if active {
                        state.with(|inner| *inner = Inner::default());
                        publish(&app);
                        deck_seen = None;
                        active = false;
                    }
                    continue;
                }
                if !active {
                    if let Some(dir) = &data_dir {
                        restore_glyph_cache(&state, dir);
                    }
                    ready_checked = now_ms();
                    active = true;
                }
                let current = current_match(&snapshot);
                let mut dirty = current.as_ref().is_some_and(|ctx| {
                    state.with(|inner| inner.tracker.begin_match(&ctx.key)) == Some(true)
                });
                let name = current.and_then(|ctx| ctx.deck);
                let dir = deck::decks_dir();
                let modified = name.as_deref().zip(dir.as_deref()).and_then(|(name, dir)| {
                    std::fs::metadata(dir.join(format!("{name}.dek")))
                        .ok()?
                        .modified()
                        .ok()
                });
                let key = (name.clone(), modified);
                if deck_seen.as_ref() != Some(&key) {
                    let own = name
                        .as_deref()
                        .zip(dir.as_deref())
                        .and_then(|(name, dir)| deck::read_aircraft(dir, name))
                        .map(|cards| own_planes(&cards))
                        .unwrap_or_default();
                    let preloaded = state
                        .with(|inner| {
                            inner.deck = name.clone();
                            inner.tracker.set_own(own.clone());
                            let unit_ids = inner.tracker.unit_ids();
                            inner.names.preload(&unit_ids, &inner.glyph_cache)
                        })
                        .unwrap_or(0);
                    if name.is_some() {
                        tracing::info!(
                            planes = own.len(),
                            preloaded,
                            "读取卡组里的战机并预热字形缓存"
                        );
                    }
                    deck_seen = Some(key);
                    dirty = true;
                }
                let now = now_ms();
                // 己方战机冷却到点：响一声。只在到点的那一秒报一次。
                let ready = state
                    .with(|inner| inner.tracker.ready_between(ready_checked, now).len())
                    .unwrap_or(0);
                ready_checked = now;
                if ready > 0 {
                    tracing::info!(planes = ready, "己方战机冷却结束");
                    crate::overlay::on_air_ready(&app);
                }
                dirty |= state.with(|inner| inner.tracker.prune(now)) == Some(true);
                if dirty {
                    publish(&app);
                }
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "无法启动空军线程");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deck_cards_become_planes_with_their_own_delays() {
        let cards = [
            deck::Card {
                unit_id: 169,
                option_ids: vec![],
                count: 2,
            },
            deck::Card {
                unit_id: 999_999,
                option_ids: vec![],
                count: 1,
            },
        ];
        let own = own_planes(&cards);
        assert_eq!(own.len(), 1);
        assert_eq!((own[0].0.name.as_str(), own[0].1), ("Su-35S", 2));
    }

    #[test]
    fn the_window_gets_cards_with_their_timers() {
        let state = AirState::default();
        state.with(|inner| {
            inner.tracker.set_own(own_planes(&[deck::Card {
                unit_id: 169,
                option_ids: vec![],
                count: 2,
            }]));
        });
        let json = serde_json::to_value(state.status()).expect("序列化");
        assert_eq!(json["namesKnown"], false);
        assert_eq!(json["own"][0]["name"], "Su-35S");
        assert_eq!(json["own"][0]["copies"], 2);
        assert_eq!(json["own"][0]["airborne"], 0);
        assert!(json["own"][0]["outOfAmmo"].as_i64().is_some());
        assert_eq!(json["own"][0]["timers"], serde_json::json!([]));
        assert!(json.get("enemy").is_none());
    }
}
