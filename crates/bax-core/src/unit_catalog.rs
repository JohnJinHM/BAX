//! 随 BAX 打包的 BA-Units 单位目录。
use crate::report::{UnitAppearance, UnitClass, UnitKind};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::LazyLock,
};

#[derive(Debug, Deserialize)]
struct Appearance(Option<String>, usize);

#[derive(Debug, Deserialize)]
struct Upgrade {
    owner: i64,
    group: i64,
    order: i64,
    cost: i64,
    replacement: i64,
    name: Option<String>,
    suffix: Option<String>,
    caption: String,
    thumbnail: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Specialization {
    pub country: u32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub version: String,
    pub units: HashMap<i64, UnitKind>,
    appearances: HashMap<i64, Appearance>,
    options: HashMap<i64, Upgrade>,
    pub specializations: BTreeMap<u32, Specialization>,
    pub unit_specs: HashMap<i64, Vec<u32>>,
}

const SOURCES: [&str; 5] = [
    include_str!("unit-catalog/1.1.0.2.json"),
    include_str!("unit-catalog/1.1.1.1.json"),
    include_str!("unit-catalog/1.2.0.3.json"),
    include_str!("unit-catalog/1.2.2.1.json"),
    include_str!("unit-catalog/1.3.0.json"),
];

static CATALOGS: LazyLock<[Catalog; SOURCES.len()]> =
    LazyLock::new(|| SOURCES.map(|raw| serde_json::from_str(raw).expect("内置 BA-Units 目录")));

// 版本未知时仍可辨认旧版才有的单位。只保留各目录共有的兵种含义。
static METADATA: LazyLock<HashMap<i64, UnitKind>> = LazyLock::new(|| {
    let mut units = HashMap::<i64, UnitKind>::new();
    for catalog in &*CATALOGS {
        for (&id, next) in &catalog.units {
            let unit = units.entry(id).or_insert_with(|| UnitKind {
                base_cost: None,
                ..next.clone()
            });
            if next.name.is_some() {
                unit.name.clone_from(&next.name);
            }
            if UnitClass::of(unit.category, unit.role) != UnitClass::of(next.category, next.role) {
                unit.category = None;
                unit.role = None;
            }
        }
    }
    units
});

pub fn latest() -> &'static Catalog {
    &CATALOGS[CATALOGS.len() - 1]
}

pub fn all() -> &'static [Catalog] {
    &*CATALOGS
}

pub fn exact(version: Option<&str>) -> Option<&'static Catalog> {
    let version = version?;
    CATALOGS.iter().find(|catalog| catalog.version == version)
}

pub fn kinds(version: Option<&str>) -> &'static HashMap<i64, UnitKind> {
    exact(version).map_or(&*METADATA, |catalog| &catalog.units)
}

/// 版本未知时，只有能解读整组选项的目录都给出相同外观时才使用改装名称。
pub fn appearance(version: Option<&str>, id: i64, options: &[i64]) -> Option<UnitAppearance> {
    if let Some(catalog) = exact(version) {
        return catalog.appearance(id, options);
    }
    if !options.is_empty() {
        let mut candidates = CATALOGS
            .iter()
            .rev()
            .filter(|catalog| {
                options.iter().all(|key| {
                    catalog
                        .options
                        .get(key)
                        .is_some_and(|option| option.owner == id)
                })
            })
            .filter_map(|catalog| catalog.appearance(id, options));
        if let Some(first) = candidates.next()
            && candidates.all(|candidate| candidate == first)
        {
            return Some(first);
        }
    }
    CATALOGS
        .iter()
        .rev()
        .find_map(|catalog| catalog.appearance(id, &[]))
}

impl Catalog {
    /// 只有选项列表覆盖所有改装组时才能算出实例的目录价格。
    pub fn price(&self, id: i64, options: &[i64]) -> Option<i64> {
        let mut cost = self.units.get(&id)?.base_cost?;
        let mut groups = BTreeSet::new();
        let mut replacement = false;
        for id_option in options {
            let option = self.options.get(id_option)?;
            if option.owner != id || !groups.insert(option.group) {
                return None;
            }
            if option.replacement != 0 && std::mem::replace(&mut replacement, true) {
                return None;
            }
            cost = cost.checked_add(option.cost)?;
        }
        (groups.len() == self.appearances.get(&id)?.1 && cost >= 0).then_some(cost)
    }

    fn appearance(&self, id: i64, option_ids: &[i64]) -> Option<UnitAppearance> {
        let base = self.units.get(&id)?;
        let mut chosen: Vec<_> = option_ids
            .iter()
            .filter_map(|id| self.options.get(id).map(|option| (*id, option)))
            .filter(|(_, option)| option.owner == id)
            .collect();
        chosen.sort_by_key(|(id, option)| (option.order, option.group, *id));
        chosen.dedup_by_key(|(id, _)| *id);
        let effective_id = chosen
            .iter()
            .rev()
            .map(|(_, option)| option.replacement)
            .find(|id| self.units.contains_key(id))
            .unwrap_or(id);
        let mut name = self.units[&effective_id]
            .name
            .clone()
            .or_else(|| base.name.clone())?;
        let mut thumbnail = self.appearances.get(&effective_id)?.0.clone();
        let mut configuration = Vec::with_capacity(chosen.len());
        for (_, option) in chosen {
            if let Some(replacement) = option.name.as_ref().filter(|s| !s.is_empty()) {
                name.clone_from(replacement);
            } else if let Some(suffix) = &option.suffix {
                name.push_str(suffix);
            }
            if option.thumbnail.is_some() {
                thumbnail.clone_from(&option.thumbnail);
            }
            configuration.push(option.caption.clone());
        }
        Some(UnitAppearance {
            name,
            thumbnail,
            configuration,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matched_version_resolves_explicit_option_names_and_thumbnails() {
        let version = Some("1.2.2.1");
        assert_eq!(appearance(version, 3, &[]).expect("基础单位").name, "BMP-3");
        assert_eq!(
            appearance(version, 3, &[470, 470]).expect("改装单位").name,
            "BMP-3M"
        );
        let epokha = appearance(version, 3, &[471]).expect("改装单位");
        assert_eq!(epokha.name, "BMP-3M Epokha");
        assert!(epokha.configuration[0].contains("Epokha"));
        assert_eq!(
            epokha.thumbnail.as_deref(),
            Some("RU_BMP3_EPOKHA-Label.webp")
        );
        assert_eq!(
            appearance(version, 3, &[413, 999_999])
                .expect("基础单位")
                .name,
            "BMP-3"
        );
        assert!(appearance(version, 999_999, &[470]).is_none());
    }

    #[test]
    fn an_unversioned_appearance_keeps_consistent_names_but_no_costs() {
        assert_eq!(
            appearance(None, 3, &[470])
                .expect("各目录一致的改装单位")
                .name,
            "BMP-3M"
        );
        assert_eq!(
            appearance(None, 3, &[999_999]).expect("基础单位").name,
            "BMP-3"
        );
        assert!(kinds(None)[&3].base_cost.is_none());
        assert!(exact(Some("1.2.2")).is_none());
    }

    #[test]
    fn option_order_does_not_change_the_label() {
        let catalog = latest();
        for &unit in catalog.units.keys() {
            let ids: Vec<_> = catalog
                .options
                .iter()
                .filter_map(|(&id, option)| (option.owner == unit).then_some(id))
                .collect();
            let reversed: Vec<_> = ids.iter().rev().copied().collect();
            assert_eq!(
                catalog.appearance(unit, &ids),
                catalog.appearance(unit, &reversed)
            );
        }
    }
}
