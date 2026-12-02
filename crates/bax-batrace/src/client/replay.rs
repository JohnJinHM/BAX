//! 下载游戏公开的完整录像。先用官方摘要确认比赛号、公开状态和解锁时间。
use super::{BatraceClient, status_error, transport_error};
use bax_core::MatchId;
use reqwest::header::ACCEPT;
use serde::Deserialize;
use std::time::Duration;
use tokio::io::{AsyncWrite, AsyncWriteExt};

const REPLAY_HOST: &str = "https://pub-a42fc71ab912452e8518924f70e2d5b4.r2.dev";
pub const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;

fn replay_url(id: MatchId) -> String {
    format!("{REPLAY_HOST}/ru/replays/fight_{id}.replay.zip")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Availability {
    id: MatchId,
    is_public: bool,
    possible_time_to_download_replay: Option<String>,
}

impl BatraceClient {
    async fn check_replay_available(&self, id: MatchId) -> Result<(), String> {
        let api = self.upstream.as_ref().ok_or("未配置游戏回放数据源")?;
        let summary = self
            .fetch_at::<Availability>(
                "stb",
                &api.api_url,
                "replay",
                &format!("/replay/{id}"),
                None,
            )
            .await
            .map_err(|err| match err {
                crate::ApiError::NotFound => "官方暂未提供本场回放".to_owned(),
                _ => format!("查询回放失败：{err}"),
            })?
            .data;
        if summary.id != id {
            return Err("回放摘要的比赛号不匹配".into());
        }
        if !summary.is_public {
            return Err("本场回放尚未公开".into());
        }
        if let Some(time) = summary.possible_time_to_download_replay {
            let available =
                chrono::DateTime::parse_from_rfc3339(&time).map_err(|_| "无法识别回放开放时间")?;
            if available > chrono::Utc::now() {
                return Err(format!(
                    "回放将于 {} 开放下载",
                    available
                        .with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M")
                ));
            }
        }
        Ok(())
    }

    /// 侧栏只确认公开 ZIP 是否已有文件，不下载正文。
    pub async fn has_public_replay(&self, id: MatchId) -> bool {
        if self.check_replay_available(id).await.is_err() {
            return false;
        }
        self.http
            .head(replay_url(id))
            .send()
            .await
            .is_ok_and(|response| {
                response.status() == reqwest::StatusCode::OK
                    && response
                        .headers()
                        .get(reqwest::header::CONTENT_LENGTH)
                        .and_then(|h| h.to_str().ok()?.parse::<u64>().ok())
                        .is_none_or(|n| (1..=MAX_ARCHIVE_BYTES).contains(&n))
            })
    }

    pub async fn download_replay(
        &self,
        id: MatchId,
        output: &mut (impl AsyncWrite + Unpin),
    ) -> Result<(), String> {
        self.check_replay_available(id).await?;
        self.copy_replay(&replay_url(id), output).await
    }

    async fn copy_replay(
        &self,
        url: &str,
        output: &mut (impl AsyncWrite + Unpin),
    ) -> Result<(), String> {
        let mut response = self
            .http
            .get(url)
            .header(ACCEPT, "application/zip")
            .timeout(Duration::from_secs(180))
            .send()
            .await
            .map_err(|e| transport_error(e).to_string())?;
        if !response.status().is_success() {
            return Err(format!(
                "回放文件下载失败：{}",
                status_error(response.status(), &response)
            ));
        }
        let too_large = "回放文件超过 256 MiB";
        if response
            .content_length()
            .is_some_and(|size| size > MAX_ARCHIVE_BYTES)
        {
            return Err(too_large.into());
        }
        let mut total = 0;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| transport_error(e).to_string())?
        {
            total += chunk.len() as u64;
            if total > MAX_ARCHIVE_BYTES {
                return Err(too_large.into());
            }
            output
                .write_all(&chunk)
                .await
                .map_err(|e| format!("保存回放失败：{e}"))?;
        }
        output
            .flush()
            .await
            .map_err(|e| format!("保存回放失败：{e}"))
    }
}
