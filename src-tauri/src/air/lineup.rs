//! Manual forecast inputs belong to one live match; the game roster itself stays unchanged.
use bax_core::PlayerId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tauri::State;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Country {
    Us,
    Ru,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Ally,
    Enemy,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lineup {
    pub ally_country: Option<Country>,
    pub enemy_country: Option<Country>,
    pub sides: BTreeMap<u64, Side>,
    /// Original connection-log spellings; an unresolved name has no history of its own.
    #[serde(default)]
    pub names: BTreeMap<String, Side>,
}
#[derive(Debug, Clone, Copy)]
enum Binding {
    Pending,
    Player(PlayerId),
    Blocked,
}

#[derive(Debug, Default)]
pub(super) struct Roster {
    eligible: Vec<PlayerId>,
    names: BTreeMap<String, Binding>,
}

fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Roster {
    pub(super) fn new<'a>(
        connecting: impl Iterator<Item = &'a str>,
        players: impl Iterator<Item = (PlayerId, Option<&'a str>, bool)>,
    ) -> Self {
        let mut roster = Self::default();
        for name in connecting.filter(|n| !n.trim().is_empty()) {
            roster
                .names
                .entry(key(name))
                .and_modify(|b| *b = Binding::Blocked)
                .or_insert(Binding::Pending);
        }
        for (id, log_name, eligible) in players {
            if eligible {
                roster.eligible.push(id);
            }
            if let Some(name) = log_name.filter(|n| !n.trim().is_empty()) {
                let binding = roster.names.entry(key(name)).or_insert(Binding::Pending);
                // Include self and spectators in the collision check before excluding them.
                *binding = match (*binding, eligible) {
                    (Binding::Pending, true) => Binding::Player(id),
                    (Binding::Player(prev), true) if prev == id => Binding::Player(id),
                    _ => Binding::Blocked,
                };
            }
        }
        roster
    }
}
impl Lineup {
    pub(super) fn retain_current(&mut self, roster: &Roster) {
        self.sides
            .retain(|id, _| roster.eligible.contains(&PlayerId(*id)));
        let mut seen = BTreeSet::new();
        let ambiguous: BTreeSet<_> = self
            .names
            .keys()
            .map(|n| key(n))
            .filter(|k| !seen.insert(k.clone()))
            .collect();
        self.names.retain(|name, _| {
            let k = key(name);
            !ambiguous.contains(&k)
                && matches!(
                    roster.names.get(&k),
                    Some(Binding::Pending | Binding::Player(_))
                )
        });
    }

    pub(super) fn opponents(&self, roster: &Roster, automatic: &[PlayerId]) -> Vec<PlayerId> {
        let by_name: BTreeMap<_, _> = self
            .names
            .iter()
            .filter_map(|(name, side)| match roster.names.get(&key(name)) {
                Some(Binding::Player(id)) => Some((*id, *side)),
                _ => None,
            })
            .collect();
        let mut ids: Vec<_> = roster
            .eligible
            .iter()
            .copied()
            .filter(
                |id| match self.sides.get(&id.get()).or_else(|| by_name.get(id)) {
                    Some(Side::Enemy) => true,
                    Some(Side::Ally) => false,
                    None => automatic.contains(id),
                },
            )
            .collect();
        ids.sort_by_key(|id| id.get());
        ids
    }
}

#[tauri::command]
pub fn set_air_lineup(
    state: State<'_, super::AirState>,
    app: State<'_, crate::app::AppState>,
    match_key: String,
    mut lineup: Lineup,
) -> Result<u32, String> {
    let snap = app.engine.snapshot();
    let ctx = super::current_match(&snap)
        .filter(|c| c.key == match_key)
        .ok_or("对局已变化，请重新打开分队")?;
    if !crate::overlay::air_prediction_enabled(&snap.ui) {
        return Err("预测已关闭".into());
    }
    lineup.retain_current(&ctx.roster);
    state
        .with(|i| i.request_lineup(match_key, lineup, snap.revision))
        .ok_or_else(|| "空军预测暂不可用".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roster(names: &[&str], rows: &[(u64, Option<&str>, bool)]) -> Roster {
        Roster::new(
            names.iter().copied(),
            rows.iter().map(|&(id, n, ok)| (PlayerId(id), n, ok)),
        )
    }

    #[test]
    fn legacy_id_overrides_keep_automatic_and_mirror_teams() {
        let r = roster(&[], &[(1, None, true), (2, None, true), (3, None, true)]);
        let auto = [PlayerId(2), PlayerId(3)];
        let mut l: Lineup =
            serde_json::from_str(r#"{"allyCountry":null,"enemyCountry":null,"sides":{}}"#)
                .expect("parse legacy lineup");
        assert_eq!(l.opponents(&r, &auto), auto);
        l.ally_country = Some(Country::Us);
        assert_eq!(l.enemy_country, None);
        l.enemy_country = l.ally_country;
        l.sides = [(1, Side::Enemy), (2, Side::Ally), (9, Side::Enemy)].into();
        assert_eq!(l.opponents(&r, &auto), [PlayerId(1), PlayerId(3)]);
        assert_eq!(l.opponents(&r, &[]), [PlayerId(1)]);
    }

    #[test]
    fn pending_enemy_gets_history_only_after_a_unique_live_id_and_id_wins() {
        let mut l: Lineup = serde_json::from_str(r#"{"allyCountry":null,"enemyCountry":null,"sides":{},"names":{"Echo":"enemy","Ghost":"enemy"}}"#).expect("parse saved lineup");
        let pending = roster(&["Echo"], &[]);
        l.retain_current(&pending);
        assert_eq!(
            serde_json::to_value(&l).expect("serialize lineup")["names"],
            serde_json::json!({"Echo":"enemy"})
        );
        assert!(l.opponents(&pending, &[]).is_empty());
        // Official roster replaces connecting names; engine/profile casing can change.
        let resolved = roster(&[], &[(12, Some(" eChO "), true), (13, None, true)]);
        l.retain_current(&resolved);
        assert_eq!(
            l.opponents(&resolved, &[PlayerId(13)]),
            [PlayerId(12), PlayerId(13)]
        );
        assert!(l.names.contains_key("Echo"));
        l.sides.insert(12, Side::Ally);
        assert_eq!(
            l.opponents(&resolved, &[PlayerId(12), PlayerId(13)]),
            [PlayerId(13)]
        );
        l.sides.clear();
        l.names.insert("Echo".into(), Side::Ally);
        assert!(l.opponents(&resolved, &[PlayerId(12)]).is_empty());
    }

    #[test]
    fn ambiguous_departed_self_and_spectator_overrides_are_discarded() {
        let r = roster(
            &["Echo", "Me", "Camera", "Twin"],
            &[
                (1, Some("Echo"), true),
                (2, Some("echo"), true),
                (3, Some("ME"), false),
                (4, Some("Camera"), false),
                (6, Some("Twin"), false),
                (7, Some("TWIN"), true),
                (8, Some("Valid"), true),
            ],
        );
        let mut l = Lineup::default();
        for n in ["Echo", "ME", "Camera", "Gone", "Twin", "Valid"] {
            l.names.insert(n.into(), Side::Enemy);
        }
        l.sides = [(3, Side::Enemy), (4, Side::Enemy), (5, Side::Enemy)].into();
        l.retain_current(&r);
        assert_eq!(l.names, [("Valid".into(), Side::Enemy)].into());
        assert!(l.sides.is_empty());
        assert_eq!(l.opponents(&r, &[]), [PlayerId(8)]);
        l.retain_current(&roster(&[], &[]));
        assert!(l.names.is_empty());
    }

    #[test]
    fn ambiguous_connection_names_and_duplicate_submitted_keys_are_not_bound() {
        let mut l = Lineup {
            names: [("Echo".into(), Side::Enemy)].into(),
            ..Default::default()
        };
        let ambiguous = roster(&["Echo", "echo"], &[(12, Some("Echo"), true)]);
        l.retain_current(&ambiguous);
        assert!(l.names.is_empty());
        assert!(l.opponents(&ambiguous, &[]).is_empty());

        let unique = roster(&["Echo"], &[(12, Some("Echo"), true)]);
        l.names = [("Echo".into(), Side::Enemy), (" echo ".into(), Side::Ally)].into();
        l.retain_current(&unique);
        assert!(l.names.is_empty());
        assert_eq!(l.opponents(&unique, &[PlayerId(12)]), [PlayerId(12)]);
    }
}
