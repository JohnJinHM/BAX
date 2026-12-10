//! Manual forecast inputs belong to one live match; the game roster itself stays unchanged.
use bax_core::PlayerId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
}
impl Lineup {
    pub(super) fn opponents(&self, players: &[PlayerId], automatic: &[PlayerId]) -> Vec<PlayerId> {
        let mut ids: Vec<_> = players
            .iter()
            .copied()
            .filter(|id| match self.sides.get(&id.get()) {
                Some(Side::Enemy) => true,
                Some(Side::Ally) => false,
                None => automatic.contains(id),
            })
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
    lineup: Lineup,
) -> Result<u32, String> {
    let snap = app.engine.snapshot();
    let ctx = super::current_match(&snap)
        .filter(|c| c.key == match_key)
        .ok_or("对局已变化，请重新打开分队")?;
    if !crate::overlay::air_prediction_enabled(&snap.ui)
        || lineup
            .sides
            .keys()
            .any(|id| !ctx.eligible.contains(&PlayerId(*id)))
    {
        return Err("预测已关闭或名单已变化".into());
    }
    state
        .with(|i| {
            let rev = i
                .requested
                .as_ref()
                .filter(|v| v.0 == match_key)
                .map_or(1, |v| v.2.saturating_add(1));
            i.requested = Some((match_key, lineup, rev));
            rev
        })
        .ok_or_else(|| "空军预测暂不可用".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_moves_change_roster_and_mirror_teams_are_valid() {
        let all = [PlayerId(1), PlayerId(2), PlayerId(3)];
        let auto = &all[1..];
        let mut l = Lineup::default();
        assert_eq!(l.opponents(&all, auto), auto);
        l.ally_country = Some(Country::Us);
        assert_eq!(l.enemy_country, None);
        l.enemy_country = l.ally_country;
        l.sides = [(1, Side::Enemy), (2, Side::Ally), (9, Side::Enemy)].into();
        assert_eq!(l.opponents(&all, auto), [PlayerId(1), PlayerId(3)]);
        assert_eq!(l.opponents(&all, &[]), [PlayerId(1)]);
    }
}
