//! 空军计时：己方卡组战机冷却与基于赛前战报的敌队固定翼预测。

pub mod deck;
pub mod forecast;
pub mod lineup;
pub mod model;
pub mod screen;
pub mod tracker;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bax_core::{MatchId, PlayerId, Team};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::battle::model::Reading;
use forecast::Forecast;
use lineup::{Lineup, Roster};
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
    pub enemy: Forecast,
}

#[derive(Debug)]
struct LineupRequest {
    key: String,
    lineup: Lineup,
    revision: u32,
    snapshot_revision: u64,
}

#[derive(Debug, Default)]
struct Inner {
    tracker: Tracker,
    requested: Option<LineupRequest>,
    enemy_ids: Vec<PlayerId>,
    enemy: Forecast,
    deck: Option<String>,
    names: screen::NameBook,
    glyph_cache: BTreeMap<i64, Vec<screen::Glyphs>>,
    glyph_cache_path: Option<PathBuf>,
}

impl Inner {
    fn request_lineup(&mut self, key: String, lineup: Lineup, snapshot_revision: u64) -> u32 {
        let revision = self
            .requested
            .as_ref()
            .filter(|r| r.key == key)
            .map_or(1, |r| r.revision.saturating_add(1));
        self.requested = Some(LineupRequest {
            key,
            lineup,
            revision,
            snapshot_revision,
        });
        revision
    }

    /// Confirm roster edits independently of slow, missing or unreadable history.
    /// An older poll must not prune a name accepted from a newer engine snapshot.
    fn sync_lineup(
        &mut self,
        key: &str,
        roster: &Roster,
        automatic: &[PlayerId],
        snapshot_revision: u64,
    ) -> Option<bool> {
        if self
            .requested
            .as_ref()
            .is_some_and(|r| r.snapshot_revision > snapshot_revision)
        {
            return None;
        }
        if self.requested.as_ref().is_some_and(|r| r.key != key) {
            self.requested = None;
        }
        let (lineup, revision) = self
            .requested
            .as_mut()
            .map(|r| {
                r.lineup.retain_current(roster);
                (r.lineup.clone(), r.revision)
            })
            .unwrap_or_default();
        let enemies = lineup.opponents(roster, automatic);
        if self.enemy.match_key == key
            && self.enemy.revision == revision
            && self.enemy.lineup == lineup
            && self.enemy_ids == enemies
        {
            return Some(false);
        }
        self.enemy = Forecast {
            match_key: key.into(),
            lineup,
            revision,
            opponents: enemies.len(),
            ..Default::default()
        };
        self.enemy_ids = enemies;
        Some(true)
    }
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
            enemy: inner.enemy.clone(),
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
    match_id: MatchId,
    deck: Option<String>,
    enemies: Vec<PlayerId>,
    roster: Roster,
    before: i64,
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
    let mut enemies = Vec::new();
    let forecast_eligible = matches!(
        current.mode,
        bax_engine::MatchMode::Ranked | bax_engine::MatchMode::Unknown
    );
    if forecast_eligible
        && current.roster_known
        && let Some(self_team @ (Team::Alpha | Team::Bravo)) = current.self_team
    {
        for p in &current.players {
            if matches!(p.team, Some(Team::Alpha | Team::Bravo))
                && p.team != Some(self_team)
                && !p.is_self
            {
                enemies.push(p.id);
            }
        }
    }
    enemies.sort_by_key(|p| p.get());
    Some(MatchContext {
        key: format!(
            "{}:{}",
            current.match_id.0,
            current.discovered_at.as_millis()
        ),
        match_id: current.match_id,
        deck: current.deck.clone(),
        enemies,
        roster: Roster::new(
            current
                .connecting_names
                .iter()
                .map(String::as_str)
                .filter(|n| {
                    forecast_eligible
                        && !snapshot
                            .persona
                            .as_ref()
                            .is_some_and(|p| p.trim().to_lowercase() == n.trim().to_lowercase())
                }),
            current.players.iter().map(|p| {
                (
                    p.id,
                    p.log_name.as_deref(),
                    forecast_eligible && !p.is_self && p.team != Some(Team::Spectators),
                )
            }),
        ),
        before: current
            .clock
            .map_or(current.discovered_at, |c| c.start_at)
            .as_millis(),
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
            let db_path = data_dir.as_ref().map(|d| d.join("bax.db"));
            let mut store = None;
            let mut active = false;
            let mut deck_seen: Option<(Option<String>, Option<SystemTime>)> = None;
            let mut intel_seen = None;
            let mut history = forecast::History::default();
            let mut ready_checked = now_ms();

            loop {
                std::thread::sleep(POLL);
                let Some(state) = app.try_state::<AirState>() else {
                    continue;
                };
                let snapshot = app.state::<crate::app::AppState>().engine.snapshot();
                if !crate::overlay::air_prediction_enabled(&snapshot.ui) {
                    if active {
                        state.with(|inner| *inner = Inner::default());
                        publish(&app);
                        store = None;
                        deck_seen = None;
                        intel_seen = None;
                        history = forecast::History::default();
                        active = false;
                    }
                    continue;
                }
                if !active {
                    if crate::battle::WINDOW_CAPTURE_AVAILABLE
                        && let Some(dir) = &data_dir
                    {
                        restore_glyph_cache(&state, dir);
                    }
                    ready_checked = now_ms();
                    active = true;
                }
                if store.is_none()
                    && let Some(path) = db_path.as_deref()
                {
                    store = bax_store::Store::open_read_only(path).ok();
                }
                let current = current_match(&snapshot);
                let mut dirty = false;

                if let Some(ctx) = &current {
                    let match_changed =
                        state.with(|inner| inner.tracker.begin_match(&ctx.key)) == Some(true);
                    if match_changed {
                        intel_seen = None;
                        dirty = true;
                    }
                } else {
                    intel_seen = None;
                    dirty |= state.with(|inner| {
                        if inner.enemy.match_key.is_empty() {
                            return false;
                        }
                        inner.enemy = Forecast::default();
                        inner.enemy_ids.clear();
                        true
                    }) == Some(true);
                }
                let capture = crate::battle::enabled(&snapshot.ui);
                if crate::battle::WINDOW_CAPTURE_AVAILABLE {
                    let name = current
                        .as_ref()
                        .filter(|_| capture)
                        .and_then(|c| c.deck.clone());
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
                }
                if let Some(ctx) = &current
                    && let Some((changed, enemies, country, revision)) = state
                        .with(|i| {
                            let changed = i.sync_lineup(
                                &ctx.key,
                                &ctx.roster,
                                &ctx.enemies,
                                snapshot.revision,
                            )?;
                            Some((
                                changed,
                                i.enemy_ids.clone(),
                                i.enemy.lineup.enemy_country,
                                i.enemy.revision,
                            ))
                        })
                        .flatten()
                {
                    if changed {
                        intel_seen = None;
                        publish(&app); // Acknowledge even when there is no history store.
                    }
                    let sig = (
                        ctx.key.clone(),
                        enemies.clone(),
                        revision,
                        ctx.before,
                        snapshot.archive.report_seq,
                        snapshot.archive.reset_seq,
                    );
                    if !enemies.is_empty()
                        && intel_seen.as_ref() != Some(&sig)
                        && let Some(st) = store.as_ref()
                    {
                        match history.forecast(
                            st,
                            &ctx.key,
                            ctx.match_id,
                            ctx.before,
                            &enemies,
                            country,
                        ) {
                            Ok(mut forecast) => {
                                state.with(|inner| {
                                    forecast.lineup = inner.enemy.lineup.clone();
                                    forecast.revision = revision;
                                    inner.enemy = forecast;
                                });
                                intel_seen = Some(sig);
                                dirty = true;
                            }
                            Err(err) => tracing::debug!(%err, "读取预测战报失败"),
                        }
                    }
                }

                if capture {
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
                }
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
    fn lineup_is_acknowledged_without_history_and_survives_later_polls() {
        use lineup::{Country, Roster, Side};
        let mut i = Inner::default();
        let pending = Roster::new(["Echo"].into_iter(), std::iter::empty());
        let resolved = Roster::new(
            std::iter::empty(),
            [(PlayerId(12), Some("ECHO"), true)].into_iter(),
        );
        let lineup = Lineup {
            names: [("Echo".into(), Side::Enemy)].into(),
            enemy_country: Some(Country::Us),
            ..Default::default()
        };
        let rev = i.request_lineup("a".into(), lineup.clone(), 20);
        assert_eq!(i.sync_lineup("a", &Roster::default(), &[], 19), None);
        assert_eq!(i.sync_lineup("a", &pending, &[], 20), Some(true));
        assert_eq!(
            (&i.enemy.lineup, i.enemy.revision, i.enemy.opponents),
            (&lineup, rev, 0)
        );
        assert_eq!(i.sync_lineup("a", &resolved, &[], 21), Some(true));
        assert_eq!(i.enemy_ids, [PlayerId(12)]);
        assert_eq!((i.enemy.opponents, i.enemy.covered), (1, 0));
        i.enemy.player_games = 4; // A successful history refresh has filled the forecast.
        assert_eq!(i.sync_lineup("a", &resolved, &[], 22), Some(false));
        assert_eq!(
            (i.enemy.player_games, i.enemy.revision, &i.enemy.lineup),
            (4, rev, &lineup)
        );
        assert_eq!(i.sync_lineup("b", &resolved, &[], 23), Some(true));
        assert_eq!(i.enemy.match_key, "b");
        assert_eq!(
            (i.enemy.revision, i.enemy.opponents, i.enemy.player_games),
            (0, 0, 0)
        );
        assert_eq!(i.enemy.lineup, Lineup::default());
    }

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
        assert_eq!(json["enemy"]["opening"], serde_json::json!([]));
    }
}
