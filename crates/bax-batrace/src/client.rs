//! HTTP 客户端。

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::time::Instant;

use bax_core::{ApiSource, MatchId, PlayerId};
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::{Response, StatusCode};
use serde::de::DeserializeOwned;

use crate::DEFAULT_BASE_URL;

pub mod replay;
mod upstream;
use crate::error::ApiError;
use crate::model::{MatchInfo, MatchReportResponse, PlayerInfoResponse, PlayerMatchesResponse};
pub use upstream::{SourceCheck, UpstreamConfig};

/// Receives each outgoing API attempt without access to its URL or response.
pub trait RequestObserver: std::fmt::Debug + Send + Sync {
    fn record_attempt(&self, source: ApiSource);
}

// reqwest follows redirects inside the executing future. Keep its attribution local to the
// logical request: concurrent lookups can target different sources, and ZIPs have no observer.
tokio::task_local! {
    static HTTP_ATTEMPT: (Arc<dyn RequestObserver>, ApiSource);
}
fn count_redirect(attempt: reqwest::redirect::Attempt<'_>) -> reqwest::redirect::Action {
    const MAX_REDIRECTS: usize = 10;
    if attempt.previous().len() <= MAX_REDIRECTS
        && matches!(attempt.url().scheme(), "http" | "https")
    {
        let _ = HTTP_ATTEMPT.try_with(|(observer, source)| observer.record_attempt(*source));
    }
    reqwest::redirect::Policy::limited(MAX_REDIRECTS).redirect(attempt)
}

/// 客户端配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    /// 站点地址，不带末尾的斜杠。
    pub base_url: String,
    /// 主源；设为 None 时仅使用 BATrace。
    pub upstream: Option<UpstreamConfig>,
    /// 应用标识，同时用作 `User-Agent` 的产品名和 `X-Client` 的值。
    ///
    /// 原型发现不带清晰标识的请求会被站点以 403 拒绝，所以每个请求都带上它。
    pub client_name: String,
    pub client_version: String,
    /// 一般请求的超时。
    pub timeout: Duration,
    /// 单个玩家资料请求的超时。开局时要并发查询十名玩家，
    /// 这个值短一些，一个卡住的请求才不会拖住整批。
    pub player_info_timeout: Duration,
    /// 是否走系统代理。默认不走：原型的经验是经过代理访问这个站点容易变慢或被拒绝。
    pub use_system_proxy: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        ClientConfig {
            base_url: DEFAULT_BASE_URL.to_owned(),
            upstream: Some(UpstreamConfig::default()),
            client_name: "BAX".to_owned(),
            client_version: env!("CARGO_PKG_VERSION").to_owned(),
            timeout: Duration::from_secs(15),
            player_info_timeout: Duration::from_secs(8),
            use_system_proxy: false,
        }
    }
}

/// 一次成功的响应：解析后的结构，加上原始 JSON 文本。
///
/// 原文留给存储层归档。结构里没有列出的字段因此不会丢，以后口径变了也能重新解析。
#[derive(Debug, Clone, PartialEq)]
pub struct Fetched<T> {
    pub data: T,
    pub raw: String,
}

#[derive(Debug, Default)]
struct SharedRequests {
    cooldowns: HashMap<String, (Instant, ApiError)>,
    cache: HashMap<String, upstream::CachedResponse>,
    in_flight: HashMap<String, std::sync::Weak<upstream::ResponseSlot>>,
}

/// BATrace 客户端。克隆的代价很低，内部共用同一个连接池。
#[derive(Debug, Clone)]
pub struct BatraceClient {
    http: reqwest::Client,
    shared: Arc<Mutex<SharedRequests>>,
    base_url: String,
    player_info_timeout: Duration,
    upstream: Option<UpstreamConfig>,
    timeout: Duration,
    checks: upstream::CheckCache,
    request_observer: Option<Arc<dyn RequestObserver>>,
}

impl BatraceClient {
    /// BATrace 公开封禁榜：只请求整榜，不上传本机玩家 ID。
    pub async fn ban_board(
        &self,
    ) -> Result<std::collections::BTreeMap<PlayerId, String>, ApiError> {
        self.ban_board_at("https://dash.batrace.top").await
    }

    async fn ban_board_at(
        &self,
        base: &str,
    ) -> Result<std::collections::BTreeMap<PlayerId, String>, ApiError> {
        #[derive(serde::Deserialize)]
        struct Row {
            id: PlayerId,
            #[serde(default)]
            name: Option<String>,
        }
        #[derive(serde::Deserialize)]
        struct Page {
            leaderboard: Vec<Row>,
            total: usize,
            offset: usize,
        }
        let page = self
            .fetch_at::<Page>(
                upstream::EndpointSource::BatraceDash,
                base,
                "leaderboard.ban",
                "/api/leaderboard/ban?limit=100000&offset=0",
                None,
            )
            .await?
            .data;
        let invalid = || ApiError::Decode("封禁榜为空、不完整或包含无效记录".into());
        if page.offset != 0 || page.total == 0 || page.total != page.leaderboard.len() {
            return Err(invalid());
        }
        let mut result = std::collections::BTreeMap::new();
        for row in page.leaderboard {
            if row.id.0 == 0
                || result
                    .insert(row.id, row.name.unwrap_or_default())
                    .is_some()
            {
                return Err(invalid());
            }
        }
        Ok(result)
    }

    pub fn with_request_observer(mut self, observer: Arc<dyn RequestObserver>) -> Self {
        self.request_observer = Some(observer);
        self
    }

    pub fn new(config: ClientConfig) -> Result<Self, ApiError> {
        if let Some(upstream) = &config.upstream {
            upstream.validate()?;
        }
        let base_url = config.base_url.trim_end_matches('/').to_owned();
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(ApiError::Config(format!("地址不合法：{base_url}")));
        }
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert(
            "X-Client",
            HeaderValue::from_str(&config.client_name)
                .map_err(|_| ApiError::Config("应用标识含有非法字符".to_owned()))?,
        );
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::custom(count_redirect))
            .retry(reqwest::retry::never()) // read_raw owns the retry budget and accounts for each attempt.
            .user_agent(format!(
                "{}/{} (+local tool)",
                config.client_name, config.client_version
            ))
            .default_headers(headers)
            .timeout(config.timeout)
            .connect_timeout(config.timeout.min(Duration::from_secs(10)));
        if !config.use_system_proxy {
            builder = builder.no_proxy();
        }
        let http = builder
            .build()
            .map_err(|err| ApiError::Config(err.to_string()))?;
        Ok(BatraceClient {
            http,
            shared: Arc::new(Mutex::new(SharedRequests::default())),
            base_url,
            player_info_timeout: config.player_info_timeout,
            upstream: config.upstream,
            timeout: config.timeout,
            checks: Arc::new(tokio::sync::Mutex::new(None)),
            request_observer: None,
        })
    }

    /// 玩家资料、累计统计和近期比赛 ID。站点没有这名玩家时返回 [`ApiError::NotFound`]。
    pub async fn player_info(&self, id: PlayerId) -> Result<Fetched<PlayerInfoResponse>, ApiError> {
        self.player_info_with_identity(id, |_| {}).await
    }

    /// Publish the basic identity as soon as it is validated, before optional supplements finish.
    pub async fn player_info_with_identity(
        &self,
        id: PlayerId,
        on_identity: impl FnOnce(crate::model::PlayerInfo),
    ) -> Result<Fetched<PlayerInfoResponse>, ApiError> {
        if self.upstream.is_some() {
            return self.combined_player(id, on_identity).await;
        }
        let fetched: Fetched<PlayerInfoResponse> = self
            .get(
                "players.info",
                &format!("/api/players/info?stbid={id}"),
                Some(self.player_info_timeout),
            )
            .await?;
        on_identity(fetched.data.info.clone().ok_or(ApiError::NotFound)?);
        Ok(fetched)
    }

    /// Trace Express 按玩家 ID 返回的当前被标记次数，撤销后可减少。
    pub async fn player_trace_count(&self, id: PlayerId) -> Result<u32, ApiError> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct TraceResponse {
            trace_count: u32,
        }
        let response: Fetched<TraceResponse> = self
            .get(
                "players.trace",
                &format!("/api/players/{id}/trace"),
                Some(self.player_info_timeout),
            )
            .await?;
        Ok(response.data.trace_count)
    }

    /// 与网站共用的搜索接口，原样传递昵称、玩家 ID 或 Steam64。
    pub async fn search_players(
        &self,
        query: &str,
    ) -> Result<Fetched<crate::model::PlayerSearchResponse>, ApiError> {
        let mut url = reqwest::Url::parse("https://localhost/api/players/search")
            .map_err(|_| ApiError::Config("无效搜索地址".into()))?;
        url.query_pairs_mut()
            .append_pair("q", query)
            .append_pair("limit", "50");
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        self.get("players.search", &path, Some(self.player_info_timeout))
            .await
    }

    /// 玩家的比赛摘要，按时间从新到旧分页。
    pub async fn player_matches(
        &self,
        id: PlayerId,
        offset: u32,
        limit: u32,
    ) -> Result<Fetched<PlayerMatchesResponse>, ApiError> {
        self.get(
            "players.matches",
            &format!("/api/players/matches?stbid={id}&offset={offset}&limit={limit}"),
            None,
        )
        .await
    }

    /// 完整战报。比赛尚未收录、或者战报还是空壳时返回 [`ApiError::NotFound`]。
    pub async fn match_report(&self, id: MatchId) -> Result<Fetched<MatchInfo>, ApiError> {
        if self.upstream.is_some() {
            return self.combined_report(id).await;
        }
        let fetched: Fetched<MatchReportResponse> = self
            .get("match", &format!("/api/match?matchid={id}"), None)
            .await?;
        match fetched.data.match_info {
            Some(info) if !info.is_empty() => Ok(Fetched {
                data: info,
                raw: fetched.raw,
            }),
            _ => Err(ApiError::NotFound),
        }
    }

    #[cfg(test)]
    async fn units(&self) -> Result<Fetched<crate::model::UnitsResponse>, ApiError> {
        self.get("units", "/api/units", None).await
    }

    /// `endpoint` 是写进诊断日志的端点类别。路径里有玩家 ID，不进诊断日志（ADR-0007）。
    async fn get<T: DeserializeOwned>(
        &self,
        endpoint: &'static str,
        path: &str,
        timeout: Option<Duration>,
    ) -> Result<Fetched<T>, ApiError> {
        self.fetch_at(
            upstream::EndpointSource::Batrace,
            &self.base_url,
            endpoint,
            path,
            timeout,
        )
        .await
    }
}

fn transport_error(err: reqwest::Error) -> ApiError {
    if err.is_timeout() {
        ApiError::Timeout
    } else {
        // 仅提供传输阶段和系统错误类别，不把请求地址或玩家 ID 写入诊断。
        use std::error::Error;
        let stage = if err.is_connect() {
            "无法连接数据源"
        } else {
            "与数据源的连接已中断"
        };
        let mut cause = err.source();
        while let Some(error) = cause {
            if let Some(io) = error.downcast_ref::<std::io::Error>() {
                return ApiError::Network(format!("{stage}（{}）", io.kind()));
            }
            cause = error.source();
        }
        ApiError::Network(stage.into())
    }
}

fn status_error(status: StatusCode, response: &Response) -> ApiError {
    match status {
        StatusCode::TOO_MANY_REQUESTS => ApiError::RateLimited {
            retry_after: response
                .headers()
                .get(RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok())
                .map(Duration::from_secs),
        },
        StatusCode::NOT_FOUND => ApiError::NotFound,
        s if s.is_server_error() => ApiError::Server { status: s.as_u16() },
        s => ApiError::Rejected { status: s.as_u16() },
    }
}

#[cfg(test)]
mod tests;
