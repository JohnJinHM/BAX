use crate::postmatch;
use bax_core::{PlayerId, report::UnitClass};
use bax_store::Store;
use serde::Serialize;
use std::collections::BTreeMap;

/// 按有效排位逐场计算八类兵种的出兵次数占比，取场均占比最高的一类。
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct UnitPreference {
    pub class: UnitClass,
    pub percent: f64,
    pub games: u32,
}

// 顺序与档案的单位偏好雷达图一致。占比相同时，使用排在前面的兵种。
const CLASSES: [UnitClass; 8] = [
    UnitClass::Recon,
    UnitClass::Infantry,
    UnitClass::Ifv,
    UnitClass::Tank,
    UnitClass::Artillery,
    UnitClass::AirDefense,
    UnitClass::Helicopter,
    UnitClass::Jet,
];

#[derive(Default)]
struct Shares {
    sums: [f64; CLASSES.len()],
    games: u32,
}

impl Shares {
    fn add_game(&mut self, deployments: impl Iterator<Item = (UnitClass, u32)>) {
        let mut counts = [0_u64; CLASSES.len()];
        for (class, count) in deployments {
            if let Some(i) = CLASSES.iter().position(|&c| c == class) {
                counts[i] += u64::from(count);
            }
        }
        let total: u64 = counts.iter().sum();
        if total > 0 {
            self.games += 1;
            for (sum, count) in self.sums.iter_mut().zip(counts) {
                *sum += count as f64 / total as f64;
            }
        }
    }

    fn preference(self) -> Option<UnitPreference> {
        if self.games == 0 {
            return None;
        }
        let mut best = 0;
        for i in 1..CLASSES.len() {
            if self.sums[i] > self.sums[best] + 1e-12 {
                best = i;
            }
        }
        Some(UnitPreference {
            class: CLASSES[best],
            games: self.games,
            percent: self.sums[best] * 100.0 / f64::from(self.games),
        })
    }
}

pub(crate) fn preferences(
    store: &Store,
    ids: &[PlayerId],
) -> bax_store::Result<BTreeMap<PlayerId, UnitPreference>> {
    let catalog = postmatch::cached_catalog(store)?;
    let mut players = BTreeMap::<PlayerId, Shares>::new();
    if !catalog.is_empty() {
        store.visit_ranked_deployments(ids, |id, deployment| {
            players
                .entry(id)
                .or_default()
                .add_game(deployment.into_iter().filter_map(|(unit, count, _)| {
                    let kind = catalog.get(&unit)?;
                    Some((UnitClass::of(kind.category, kind.role), count))
                }));
        })?;
    }
    Ok(players
        .into_iter()
        .filter_map(|(id, shares)| Some((id, shares.preference()?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_uses_ranked_original_owners_and_only_requested_players() -> bax_store::Result<()> {
        use bax_core::{MatchId, Timestamp};
        let mut store = Store::open_in_memory()?;
        let at = Timestamp::from_millis(1000);
        let ids = [PlayerId(1), PlayerId(2), PlayerId(3), PlayerId(4)];
        let ranked = r#"{"matchInfo":{"Data":{
            "1":{"TransferredUnits":{"shared":{"Id":10}}},
            "2":{"UnitData":{"shared":{"Id":10},"own":{"Id":20}}},
            "3":{"UnitData":{"unknown":{"Id":30}}},
            "5":{"UnitData":{"own":{"Id":10}}}
        }}}"#;
        for (id, raw) in [
            (1, ranked.to_owned()),
            (2, ranked.replace("\"Data\"", "\"Type\":1,\"Data\"")),
            (3, ranked.replace("\"5\":", "\"-5\":")),
        ] {
            store.save_report_with_players(MatchId(id), &raw, Default::default(), at)?;
        }
        assert!(preferences(&store, &ids)?.is_empty());
        store.set_reference(
            postmatch::UNITS_KEY,
            r#"{"units":[{"id":10,"category_type":6},{"id":20,"category_type":1}]}"#,
            at,
        )?;
        let results = preferences(&store, &ids)?;
        assert_eq!(results.len(), 2);
        for (id, class) in [(1, UnitClass::Jet), (2, UnitClass::Infantry)] {
            let result = &results[&PlayerId(id)];
            assert_eq!(
                (result.class, result.games, result.percent),
                (class, 1, 100.)
            );
        }
        Ok(())
    }

    #[test]
    fn weights_matches_equally_and_ignores_non_combat_deployments() {
        let mut shares = Shares::default();
        shares.add_game([(UnitClass::Transport, 10), (UnitClass::Other, 3)].into_iter());
        assert!(shares.preference().is_none());
        let mut shares = Shares::default();
        for game in [
            vec![(UnitClass::Jet, 10), (UnitClass::Supply, 100)],
            vec![(UnitClass::Infantry, 1)],
            vec![(UnitClass::Infantry, 2), (UnitClass::Jet, 2)],
            vec![(UnitClass::Other, 5)],
        ] {
            shares.add_game(game.into_iter());
        }
        let preference = shares.preference().expect("eligible games");
        assert_eq!(preference.class, UnitClass::Infantry);
        assert_eq!(preference.games, 3);
        assert_eq!(preference.percent, 50.);
    }
}
