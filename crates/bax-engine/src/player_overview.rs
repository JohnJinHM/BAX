//! Compact projections for the overlay's player hover card.
use crate::{
    ProfileSummary, UnitPreference, engine::OpeningUnit, postmatch,
    radar_distribution::PlayerTotals,
};
use bax_core::{PlayerId, report::UnitKind};
use bax_store::Store;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PlayerOverview {
    profile: Option<ProfileSummary>,
    games: u32,
    destruction_games: u32,
    loss_games: u32,
    efficiency_games: u32,
    combat: [Option<f64>; 4],
    preference: Option<UnitPreference>,
    deployed: ModelRanking,
    opening: ModelRanking,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct RankedModel {
    unit: OpeningUnit,
    games: u32,
    score: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
struct ModelRanking {
    samples: u32,
    total_score: i64,
    top: Vec<RankedModel>,
}

#[derive(Default)]
struct ModelTotals {
    samples: u32,
    total_score: i64,
    models: BTreeMap<i64, (u32, i64)>,
}
impl ModelTotals {
    fn record(&mut self, id: i64, score: i64) {
        let entry = self.models.entry(id).or_default();
        entry.0 += 1;
        entry.1 += score;
        self.total_score += score;
    }

    fn ranking(self, catalog: &HashMap<i64, UnitKind>, opening: bool) -> ModelRanking {
        let mut entries: Vec<_> = self.models.into_iter().collect();
        let metric = |counts: &(u32, i64)| {
            if opening {
                i64::from(counts.0)
            } else {
                counts.1
            }
        };
        entries.sort_unstable_by_key(|(_, counts)| std::cmp::Reverse(metric(counts)));
        // The UI applies its locale-aware tie breaker before displaying the first five.
        let cutoff = entries.get(4).map_or(0, |(_, counts)| metric(counts));
        let top = entries
            .into_iter()
            .take_while(|(_, counts)| metric(counts) >= cutoff)
            .map(|(id, (games, score))| RankedModel {
                unit: OpeningUnit::from_catalog(id, catalog.get(&id)),
                games,
                score,
            })
            .collect();
        ModelRanking {
            samples: self.samples,
            total_score: self.total_score,
            top,
        }
    }
}

pub(crate) fn from_archive(store: &Store, id: PlayerId) -> bax_store::Result<PlayerOverview> {
    let profile = store
        .player(id)?
        .and_then(|p| ProfileSummary::from_json(p.profile_json.as_deref()?));
    let catalog = postmatch::cached_catalog(store)?;
    let mut totals = PlayerTotals::default();
    let mut deployed = ModelTotals::default();
    let mut opening = ModelTotals::default();
    let mut recent = 0;
    store.visit_player_overview_games(id, |game, start, deployments| {
        totals.add(&game, &catalog);
        if recent >= 20 {
            return;
        }
        recent += 1;
        // The deployment index contains one row per original owner and model in each match.
        if let Some(values) = &game.model_values {
            deployed.samples += 1;
            for &(model, _, _) in deployments {
                if let Some(&score) = values.get(&model).filter(|&&score| score > 0) {
                    deployed.record(model, score);
                }
            }
        }
        if let Some(start) = start
            && deployments.iter().any(|d| d.2.is_some())
        {
            opening.samples += 1;
            let end = start.as_millis() / 1000 + 180;
            for &(model, _, spawned) in deployments {
                if spawned.is_some_and(|at| at < end) {
                    opening.record(model, 0);
                }
            }
        }
    })?;
    let mean = |sum: f64, n: u32| (n > 0).then(|| sum / f64::from(n));

    Ok(PlayerOverview {
        profile,
        games: totals.combat_games,
        destruction_games: totals.destruction_games,
        loss_games: totals.loss_games,
        efficiency_games: totals.efficiency_games,
        combat: [
            mean(totals.destruction_per_45, totals.destruction_games),
            mean(totals.objectives, totals.combat_games),
            mean(totals.loss_per_45, totals.loss_games),
            mean(totals.efficiency, totals.efficiency_games),
        ],
        preference: totals.preference.preference(),
        deployed: deployed.ranking(&catalog, false),
        opening: opening.ranking(&catalog, true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bax_core::{MatchId, Timestamp};
    use bax_store::ReportMeta;
    use serde_json::json;

    #[test]
    fn radar_uses_lifetime_games_and_model_rankings_use_only_the_latest_twenty()
    -> bax_store::Result<()> {
        let mut store = Store::open_in_memory()?;
        let start = Timestamp::from_millis(1_000_000);
        store.set_reference(
            postmatch::UNITS_KEY,
            r#"{"units":[{"id":10,"category_type":0},{"id":20,"category_type":1}]}"#,
            start,
        )?;
        for id in 1..=23 {
            let mut player = json!({"Id":1,"Destruction":id,"DestructionScore":id*120,"LossesScore":id*60,"TotalSpawnedUnitScore":30,
                "UnitData":{"a":{"Id":10,"Cost":30,"SpawnTime":1179},"b":{"Id":20,"Cost":70,"SpawnTime":1180}}});
            if id == 1 {
                player["UnitData"]["old"] = json!({"Id":99,"Cost":9999,"SpawnTime":1000});
            }
            if id == 22 {
                player["TeamId"] = json!(100);
            }
            let mut report = json!({"matchInfo":{"Data":{"1":player}}});
            if id == 23 {
                report["matchInfo"]["Type"] = json!(1);
            }
            store.save_report_with_players(
                MatchId(id),
                &report.to_string(),
                ReportMeta {
                    start_time: Some(start),
                    duration_secs: match id {
                        1 => Some(60),
                        21 => None,
                        _ => Some(900),
                    },
                    ..Default::default()
                },
                start,
            )?;
        }
        let view = from_archive(&store, PlayerId(1))?;
        assert_eq!(view.games, 21);
        assert_eq!(view.efficiency_games, 20);
        assert_eq!(view.destruction_games, 19);
        assert_eq!(view.loss_games, 19);
        assert_eq!(view.combat, [Some(3960.), Some(0.), Some(1980.), Some(3.4)]);
        let preference = view.preference.expect("20 fully classified games");
        assert_eq!(preference.games, 20);
        assert!((preference.percents[&bax_core::report::UnitClass::Recon] - 30.).abs() < 1e-9);
        assert_eq!(
            (view.deployed.samples, view.deployed.total_score),
            (20, 2000)
        );
        assert_eq!(
            view.deployed
                .top
                .iter()
                .map(|m| (m.unit.id, m.games, m.score))
                .collect::<Vec<_>>(),
            [(20, 20, 1400), (10, 20, 600)]
        );
        assert_eq!(view.opening.samples, 20);
        assert_eq!(view.opening.top.len(), 1);
        assert_eq!(view.opening.top[0].unit.id, 10);
        let empty = from_archive(&store, PlayerId(999))?;
        assert_eq!(empty.combat, [None; 4]);
        assert_eq!(empty.opening.samples, 0);
        assert!(empty.preference.is_none());
        Ok(())
    }
}
