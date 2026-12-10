//! 从实际出兵约束求唯一专精组合，按已有战报统计场次。
use crate::ProfileSummary;
use bax_core::{
    PlayerId,
    unit_catalog::{self, Catalog, Specialization},
};
use bax_store::Store;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct SpecPreference {
    pub ids: Vec<u32>,
    pub name: String,
    pub games: u32,
}

pub(crate) fn entry(ids: Vec<u32>, games: u32) -> SpecPreference {
    let name = ids
        .iter()
        .map(|id| {
            unit_catalog::latest()
                .specializations
                .get(id)
                .map(|entry| entry.name.clone())
                .unwrap_or_else(|| format!("专精 #{id}"))
        })
        .collect::<Vec<_>>()
        .join(" + ");
    SpecPreference { ids, name, games }
}

fn catalog(version: Option<&str>) -> &'static Catalog {
    unit_catalog::exact(version).unwrap_or_else(unit_catalog::latest)
}

pub(crate) fn infer(units: &BTreeSet<i64>, version: Option<&str>) -> Option<Vec<u32>> {
    let infer_catalog =
        |catalog: &Catalog| infer_units(units, &catalog.specializations, &catalog.unit_specs);
    if let Some(catalog) = unit_catalog::exact(version) {
        return infer_catalog(catalog);
    }
    let mut candidates = unit_catalog::all()
        .iter()
        .filter(|catalog| units.iter().all(|id| catalog.units.contains_key(id)))
        .map(infer_catalog);
    let first = candidates.next()??;
    candidates
        .all(|result| result.as_ref() == Some(&first))
        .then_some(first)
}

fn infer_units(
    units: &BTreeSet<i64>,
    specializations: &BTreeMap<u32, Specialization>,
    unit_specs: &HashMap<i64, Vec<u32>>,
) -> Option<Vec<u32>> {
    let constraints: Vec<_> = units.iter().filter_map(|id| unit_specs.get(id)).collect();
    if constraints.is_empty() {
        return None;
    }
    let mut candidates = vec![];
    for (&a, country) in specializations {
        for (&b, other_country) in specializations.range((a + 1)..) {
            if country.country == other_country.country
                && constraints
                    .iter()
                    .all(|specs| specs.contains(&a) || specs.contains(&b))
            {
                candidates.push(vec![a, b]);
            }
        }
    }
    (candidates.len() == 1).then(|| candidates.remove(0))
}

pub(crate) fn enrich(profile: &mut ProfileSummary, store: &Store, id: PlayerId) {
    let Ok(reports) = store.recent_player_units(id, 30) else {
        return;
    };
    let mut counts = BTreeMap::<Vec<u32>, u32>::new();
    let mut pairs = BTreeMap::<Vec<u32>, u32>::new();
    profile.favorite_specs.clear();
    profile.favorite_spec_pairs.clear();
    profile.last_specs.clear();
    profile.country_specs.clear();
    profile.last_spec_match = reports.first().map(|report| report.match_id);
    profile.spec_sample_matches = reports.len() as u32;
    profile.spec_identified_matches = 0;
    for (index, report) in reports.into_iter().enumerate() {
        let version = report.game_version.as_deref();
        let Some(pair) = infer(&report.units, version) else {
            continue;
        };
        profile.spec_identified_matches += 1;
        if let Some(spec) = catalog(version).specializations.get(&pair[0]) {
            profile
                .country_specs
                .entry(spec.country as u8)
                .or_insert_with(|| pair.iter().map(|&id| entry(vec![id], 1)).collect());
        }
        if index == 0 {
            profile.last_specs = pair.iter().map(|&id| entry(vec![id], 1)).collect();
        }
        for &id in &pair {
            *counts.entry(vec![id]).or_default() += 1;
        }
        *pairs.entry(pair).or_default() += 1;
    }
    let rank = |counts: BTreeMap<Vec<u32>, u32>| {
        let mut entries: Vec<_> = counts
            .into_iter()
            .map(|(ids, games)| entry(ids, games))
            .collect();
        entries.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.ids.cmp(&b.ids)));
        entries
    };
    profile.favorite_specs = rank(counts);
    profile.favorite_spec_pairs = rank(pairs);
}

pub(crate) fn from_store(raw: Option<&str>, store: &Store, id: PlayerId) -> Option<ProfileSummary> {
    let mut profile = raw.and_then(ProfileSummary::from_json)?;
    enrich(&mut profile, store, id);
    Some(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bax_batrace::model::MatchReportResponse;

    #[test]
    fn an_unknown_version_does_not_pick_between_disagreeing_catalogs() {
        let units = [2, 52].into();
        assert_eq!(infer(&units, Some("1.1.0.2")), Some(vec![4, 5]));
        assert_eq!(infer(&units, Some("1.3.0")), Some(vec![4, 13]));
        assert_eq!(infer(&units, None), None);
    }

    #[test]
    fn an_unversioned_result_requires_every_covering_catalog_to_agree() {
        assert_eq!(infer(&[4, 12].into(), None), Some(vec![8, 12]));
        assert_eq!(infer(&[4, 117].into(), None), None);
        assert_eq!(infer(&[2, 14, 999_999].into(), None), None);
    }

    #[test]
    fn only_unique_compatible_pairs_are_counted() {
        let specs = [(1, 1), (2, 1), (3, 1), (4, 2)]
            .into_iter()
            .map(|(id, country)| {
                (
                    id,
                    Specialization {
                        country,
                        name: String::new(),
                    },
                )
            })
            .collect();
        let units = [(10, vec![1]), (20, vec![2]), (30, vec![3]), (40, vec![4])].into();
        let infer = |ids: &[i64]| infer_units(&ids.iter().copied().collect(), &specs, &units);
        assert_eq!(infer(&[10, 20, 999]), Some(vec![1, 2]));
        assert_eq!(infer(&[10]), None);
        assert_eq!(infer(&[10, 20, 30]), None);
        assert_eq!(infer(&[10, 40]), None);
        assert_eq!(infer(&[999]), None);
    }
    #[test]
    fn transfers_belong_to_original_deployer() {
        let report = serde_json::json!({"Data": {
            "101": {"Id":101,"UnitData":{"a":{"Id":12},"b":{"Id":9}}},
            "102": {"Id":102,"TransferredUnits":{"b":{"Id":9}},"UnitData":{"c":{"Id":14},"d":{"Id":2}}}
        }});
        let mut store = Store::open_in_memory().expect("store");
        let id = bax_core::MatchId(900001);
        store
            .save_report(
                id,
                &serde_json::json!({"matchInfo": report}).to_string(),
                Default::default(),
                bax_core::Timestamp::from_secs(10),
            )
            .expect("归档");
        let units = store
            .indexed_report(id)
            .expect("出兵单位")
            .expect("已归档")
            .units;
        assert_eq!(infer(&units[&PlayerId(101)], None), Some(vec![12, 15]));
        assert_eq!(infer(&units[&PlayerId(102)], None), Some(vec![3, 4]));
    }

    #[test]
    fn history_counts_unique_pairs_and_does_not_use_an_older_pair_as_latest() {
        use bax_core::{MatchId, Timestamp};
        let mut store = Store::open_in_memory().expect("store");
        for (id, units) in [
            (900001, vec![12, 9]),
            (900002, vec![12, 4]),
            (900003, vec![12]),
        ] {
            let units: BTreeMap<_, _> = units
                .into_iter()
                .enumerate()
                .map(|(i, id)| (i.to_string(), serde_json::json!({"Id":id})))
                .collect();
            let raw = serde_json::json!({"matchInfo":{"StartTime":id,"Data":{"101":{"Id":101,"UnitData":units}}}}).to_string();
            let report: MatchReportResponse = serde_json::from_str(&raw).expect("json");
            store
                .save_report(
                    MatchId(id),
                    &raw,
                    crate::postmatch::report_meta(report.match_info.as_ref().expect("info")),
                    Timestamp::from_millis(10),
                )
                .expect("save");
        }
        let mut summary = ProfileSummary::from_json(
            r#"{"info":{"id":101},"statInfo":{"specExp":{"3":320000,"4":320000}}}"#,
        )
        .expect("profile");
        enrich(&mut summary, &store, PlayerId(101));
        assert_eq!(summary.spec_sample_matches, 3);
        assert_eq!(summary.spec_identified_matches, 2);
        assert_eq!(summary.favorite_specs[0].ids, vec![12]);
        assert_eq!(summary.favorite_specs[0].games, 2);
        assert!(summary.last_specs.is_empty());
        assert_eq!(
            summary.country_specs[&1]
                .iter()
                .map(|s| s.ids[0])
                .collect::<Vec<_>>(),
            vec![8, 12]
        );
        assert!(!summary.country_specs.contains_key(&2));
        assert_eq!(summary.last_spec_match, Some(MatchId(900003)));
        assert_eq!(
            store
                .recent_player_reports(PlayerId(101), 2)
                .expect("query")
                .len(),
            2
        );
        assert!(
            store
                .recent_player_reports(PlayerId(999), 20)
                .expect("query")
                .is_empty()
        );
    }
}
