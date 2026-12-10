//! Gross deployment value by original owner and base model. A NULL index marks an
//! incomplete player-game; it must never contribute a partially priced denominator.
use crate::Result;
use bax_core::loadout;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const CATALOG_VALUE_REVISION: &str = "reports.unitCatalog.1.3.0";

#[derive(Default)]
struct Instance<'a> {
    deployment: Option<(i64, &'a Value)>,
    copies: Vec<&'a Value>,
}

fn price(version: Option<&str>, model: i64, detail: &Value, transfer: &Value) -> Option<i64> {
    if let Some(cost) = loadout::recorded_cost(detail.get("Cost"))
        .or_else(|| loadout::recorded_cost(transfer.get("Cost")))
    {
        return Some(cost);
    }
    let catalog = bax_core::unit_catalog::exact(version)?;
    let options = detail
        .get("OptionIds")
        .filter(|v| !v.is_null())
        .or_else(|| transfer.get("OptionIds").filter(|v| !v.is_null()));
    let selected = match options {
        None => Vec::new(),
        Some(list) => list
            .as_array()?
            .iter()
            .map(Value::as_i64)
            .collect::<Option<Vec<_>>>()?,
    };
    catalog.price(model, &selected)
}

fn model_values(raw: &str, version: Option<&str>) -> BTreeMap<i64, BTreeMap<i64, i64>> {
    // Most pre-1.3 archives have neither a recorded version nor an instance price.
    // Escaped property names still go through the JSON parser.
    if bax_core::unit_catalog::exact(version).is_none()
        && !raw.contains("\"Cost\"")
        && !raw.contains("\\u")
    {
        return BTreeMap::new();
    }
    let Ok(report) = serde_json::from_str::<Value>(raw) else {
        return BTreeMap::new();
    };
    let Some(players) = report.pointer("/matchInfo/Data").and_then(Value::as_object) else {
        return BTreeMap::new();
    };
    let mut instances = HashMap::<&str, Instance>::new();
    let mut incomplete = BTreeSet::new();
    for (key, p) in players {
        let Some(player) = p["Id"].as_i64().or_else(|| key.parse().ok()) else {
            continue;
        };
        for (field, transferred) in [("UnitData", false), ("TransferredUnits", true)] {
            let Some(records) = p[field].as_object() else {
                continue;
            };
            for (key, unit) in records {
                let record = instances.entry(key).or_default();
                if transferred {
                    record.copies.push(unit);
                } else if let Some((previous, _)) = record.deployment.replace((player, unit)) {
                    incomplete.extend([previous, player]);
                }
            }
        }
    }
    let mut sums = BTreeMap::<i64, BTreeMap<i64, i64>>::new();
    for record in instances.into_values() {
        let Some((owner, detail)) = record.deployment else {
            continue;
        };
        if owner < 0 || incomplete.contains(&owner) {
            continue;
        }
        let Some(model) = detail["Id"].as_i64() else {
            incomplete.insert(owner);
            continue;
        };
        // Only use a transfer copy to fill missing price/loadout data on its
        // matching deployment. Multiple recipients must agree on the price.
        let mut prices = record
            .copies
            .iter()
            .filter(|copy| copy["Id"].as_i64() == Some(model))
            .filter_map(|copy| price(version, model, detail, copy));
        let value = match prices.next() {
            Some(v) => prices.all(|p| p == v).then_some(v),
            None => price(version, model, detail, &Value::Null),
        };
        let total = sums.entry(owner).or_default().entry(model).or_default();
        if let Some(value) = value.and_then(|v| total.checked_add(v)) {
            *total = value;
        } else {
            incomplete.insert(owner);
        }
    }
    sums.retain(|id, _| !incomplete.contains(id));
    sums
}

fn write(conn: &Connection, id: i64, raw: &str, version: Option<&str>) -> Result<()> {
    let mut update = conn.prepare_cached(
        "UPDATE report_player_units SET model_values=?3 WHERE match_id=?1 AND player_id=?2",
    )?;
    for (player, models) in model_values(raw, version) {
        update.execute(params![
            id,
            player,
            serde_json::to_string(&models).expect("numeric map")
        ])?;
    }
    Ok(())
}

pub(crate) fn saved(conn: &Connection, id: i64, raw: &str) -> Result<()> {
    let version: Option<String> = conn
        .query_row("SELECT game_version FROM matches WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .optional()?
        .flatten();
    write(conn, id, raw, version.as_deref())
}

pub(crate) fn version_changed(conn: &Connection, id: i64, version: Option<&str>) -> Result<()> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT raw FROM match_reports WHERE match_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(raw) = raw {
        conn.execute(
            "UPDATE report_player_units SET model_values=NULL WHERE match_id=?1",
            [id],
        )?;
        write(conn, id, &raw, version)?;
    }
    Ok(())
}

pub(crate) fn backfill(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare("SELECT r.match_id,r.raw,m.game_version FROM match_reports r LEFT JOIN matches m ON m.id=r.match_id")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        write(
            conn,
            r.get(0)?,
            &r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?.as_deref(),
        )?;
    }
    Ok(())
}

/// Fill price indexes for newly supported versions without changing the database schema.
pub(crate) fn refresh_catalog_values(conn: &mut Connection) -> Result<()> {
    let applied = |conn: &Connection| -> rusqlite::Result<bool> {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings WHERE key=?1)",
            [CATALOG_VALUE_REVISION],
            |r| r.get(0),
        )
    };
    if applied(conn)? {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if !applied(&tx)? {
        let mut stmt = tx.prepare(
            "SELECT r.match_id,r.raw,m.game_version FROM matches m JOIN match_reports r ON r.match_id=m.id
             WHERE m.game_version IN ('1.1.0.2','1.1.1.1','1.2.0.3','1.3.0')",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            write(
                &tx,
                row.get(0)?,
                &row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?.as_deref(),
            )?;
        }
        tx.execute(
            "INSERT INTO settings(key,value) VALUES(?1,'true')",
            [CATALOG_VALUE_REVISION],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use bax_core::{MatchId, PlayerId, Timestamp};

    #[test]
    fn existing_versioned_reports_are_repriced_without_changing_the_schema() -> Result<()> {
        let dir = tempfile::tempdir().expect("库目录");
        let path = dir.path().join("archive.db");
        let mut store = Store::open(&path)?;
        let schema = store.schema_version()?;
        let raw =
            r#"{"matchInfo":{"Data":{"11":{"UnitData":{"a":{"Id":3,"OptionIds":[470,472]}}}}}}"#;
        for (id, version) in [(1, "1.1.0.2"), (2, "1.3.1")] {
            store.save_report(
                MatchId(id),
                raw,
                Default::default(),
                Timestamp::from_secs(50),
            )?;
            store.conn.execute("INSERT INTO matches(id,discovered_at,phase,game_version) VALUES(?1,50000,'ended',?2)", params![crate::store::id_to_db(id), version])?;
        }
        store.conn.execute(
            "DELETE FROM settings WHERE key=?1",
            [CATALOG_VALUE_REVISION],
        )?;
        drop(store);

        let store = Store::open(&path)?;
        assert_eq!(store.schema_version()?, schema);
        let prices: BTreeMap<_, _> = store
            .player_fights(PlayerId(11), None)?
            .into_iter()
            .map(|fight| (fight.id, fight.model_values))
            .collect();
        assert_eq!(prices[&MatchId(1)], Some(BTreeMap::from([(3, 85)])));
        assert_eq!(prices[&MatchId(2)], None);
        assert_eq!(store.setting::<bool>(CATALOG_VALUE_REVISION)?, Some(true));
        Ok(())
    }

    #[test]
    fn multiple_recipients_do_not_duplicate_value_and_partial_loadouts_remain_unknown() {
        let raw = r#"{"matchInfo":{"Data":{
           "1":{"TransferredUnits":{"moved":{"Id":3}},"UnitData":{"a":{"Id":2,"Cost":1}}},
           "2":{"TransferredUnits":{"moved":{"Id":3}},"UnitData":{"b":{"Id":2,"Cost":1}}},
           "3":{"UnitData":{"moved":{"Id":3,"Cost":40},"c":{"Id":2,"Cost":0}}},
           "4":{"UnitData":{"d":{"Id":2,"Cost":60},"unknown":{"Id":3,"OptionIds":[470]}}}
        }}}"#;
        assert_eq!(
            model_values(raw, Some(loadout::VERSION)),
            BTreeMap::from([
                (1, [(2, 1)].into()),
                (2, [(2, 1)].into()),
                (3, [(2, 0), (3, 40)].into())
            ])
        );
    }
}
