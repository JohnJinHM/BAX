//! 本机数据源请求计数。

use std::path::Path;

use bax_core::{ApiSource, Timestamp};
use rusqlite::{Connection, params};

use crate::{Result, db};

const WINDOW_MS: i64 = 24 * 60 * 60 * 1000;
const MIGRATIONS: &[&str] = &["CREATE TABLE api_requests (
    requested_at INTEGER NOT NULL,
    source       TEXT NOT NULL CHECK (source IN ('stb', 'batrace')),
    count        INTEGER NOT NULL,
    PRIMARY KEY (requested_at, source)
) STRICT, WITHOUT ROWID;"];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ApiRequestCounts {
    pub stb: u32,
    pub batrace: u32,
    pub total: u32,
}

#[derive(Debug)]
pub struct ApiRequestStore(Connection);

impl ApiRequestStore {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self(db::open(Some(path), MIGRATIONS, false)?))
    }

    pub fn record(&mut self, source: ApiSource, now: Timestamp) -> Result<()> {
        let source = match source {
            ApiSource::Stb => "stb",
            ApiSource::Batrace => "batrace",
        };
        let tx = self.0.transaction()?;
        tx.execute(
            "DELETE FROM api_requests WHERE requested_at <= ?1",
            [now.plus_millis(-WINDOW_MS).as_millis()],
        )?;
        tx.execute(
            "INSERT INTO api_requests (requested_at, source, count) VALUES (?1, ?2, 1)
             ON CONFLICT(requested_at, source) DO UPDATE SET count = count + 1",
            params![now.as_millis(), source],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn counts(&self, now: Timestamp) -> Result<ApiRequestCounts> {
        Ok(self.0.query_row(
            "SELECT COALESCE(SUM(count) FILTER (WHERE source = 'stb'), 0),
                    COALESCE(SUM(count) FILTER (WHERE source = 'batrace'), 0),
                    COALESCE(SUM(count), 0)
             FROM api_requests
             WHERE requested_at > ?1 AND requested_at <= ?2",
            params![now.plus_millis(-WINDOW_MS).as_millis(), now.as_millis()],
            |row| {
                Ok(ApiRequestCounts {
                    stb: row.get(0)?,
                    batrace: row.get(1)?,
                    total: row.get(2)?,
                })
            },
        )?)
    }
}
