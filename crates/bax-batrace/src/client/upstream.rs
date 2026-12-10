use super::*;
use serde::Serialize;
use serde_json::{Value, json};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamConfig {
    pub api_url: String,
    pub reports_url: String,
}

impl Default for UpstreamConfig {
    fn default() -> Self {
        Self {
            api_url: "https://api.brokenarrowgame.tech".into(),
            reports_url: "https://s3.brokenarrowgame.tech".into(),
        }
    }
}

impl UpstreamConfig {
    pub(super) fn validate(&self) -> Result<(), ApiError> {
        for base in [&self.api_url, &self.reports_url] {
            let url =
                reqwest::Url::parse(base).map_err(|_| ApiError::Config("主源地址不合法".into()))?;
            if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() {
                return Err(ApiError::Config("主源地址不合法".into()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCheck {
    pub name: String,
    pub available: bool,
    pub message: String,
    pub latency_ms: u64,
    pub checked_at: u64,
    pub retry_after_secs: Option<u64>,
    #[serde(skip)]
    source: EndpointSource,
    #[serde(skip)]
    endpoint: &'static str,
}

pub(super) type CheckCache = Arc<tokio::sync::Mutex<Option<(Instant, Vec<SourceCheck>)>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EndpointSource {
    GameApi,
    GameReports,
    Batrace,
    BatraceDash,
}

impl EndpointSource {
    fn tag(self) -> &'static str {
        match self {
            Self::GameApi => "upstream",
            Self::GameReports => "reports",
            Self::Batrace => "batrace",
            Self::BatraceDash => "batrace-dash",
        }
    }

    fn data_source(self) -> ApiSource {
        match self {
            Self::GameApi | Self::GameReports => ApiSource::Stb,
            Self::Batrace | Self::BatraceDash => ApiSource::Batrace,
        }
    }
}

pub(super) const GAME_API: EndpointSource = EndpointSource::GameApi;
const MAX_CACHED_BYTES: usize = 512 * 1024;
pub(super) type ResponseSlot = tokio::sync::Mutex<Option<Arc<String>>>;

#[derive(Debug)]
pub(super) struct CachedResponse {
    raw: Arc<String>,
    expires: Instant,
    used: Instant,
}

enum Lookup {
    Hit(Arc<String>),
    Pending(Arc<ResponseSlot>),
}

impl SharedRequests {
    fn lookup(&mut self, url: &str) -> Lookup {
        let now = Instant::now();
        if let Some(entry) = self.cache.get_mut(url)
            && entry.expires > now
        {
            entry.used = now;
            return Lookup::Hit(entry.raw.clone());
        }
        if let Some(slot) = self.in_flight.get(url).and_then(|weak| weak.upgrade()) {
            return Lookup::Pending(slot);
        }
        self.in_flight.retain(|_, weak| weak.strong_count() > 0);
        let slot = Arc::new(ResponseSlot::default());
        self.in_flight.insert(url.to_owned(), Arc::downgrade(&slot));
        Lookup::Pending(slot)
    }

    fn remember(&mut self, url: String, raw: Arc<String>, ttl: Duration) {
        let now = Instant::now();
        if self.cache.len() >= 128 && !self.cache.contains_key(&url) {
            self.cache.retain(|_, entry| entry.expires > now);
            if self.cache.len() >= 128
                && let Some(oldest) = self
                    .cache
                    .iter()
                    .min_by_key(|(_, entry)| entry.used)
                    .map(|(key, _)| key.clone())
            {
                self.cache.remove(&oldest);
            }
        }
        self.cache.insert(
            url,
            CachedResponse {
                raw,
                expires: now + ttl,
                used: now,
            },
        );
    }
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<Fetched<T>, ApiError> {
    let raw = value.to_string();
    let data = serde_json::from_str(&raw).map_err(|e| ApiError::Decode(e.to_string()))?;
    Ok(Fetched { data, raw })
}

// Only this integer target is emitted as a floating point number by the upstream.
// Preserve fractional damage/rating values; never silently truncate supply points.
fn normalize_report(value: &mut Value) -> Result<(), ApiError> {
    if let Some(players) = value.get_mut("Data").and_then(Value::as_object_mut) {
        for player in players.values_mut() {
            if let Some(units) = player.get_mut("UnitData").and_then(Value::as_object_mut) {
                for unit in units.values_mut() {
                    if let Some(v) = unit.get_mut("TotalSupplyPointsConsumed")
                        && !v.is_null()
                        && v.as_i64().is_none()
                    {
                        let n = v
                            .as_f64()
                            .filter(|n| {
                                n.is_finite()
                                    && n.fract() == 0.0
                                    && *n >= i64::MIN as f64
                                    && *n < 9_223_372_036_854_775_808.0
                            })
                            .ok_or_else(|| {
                                ApiError::Decode("单位补给消耗量（kg）不是有效整数".into())
                            })?;
                        *v = json!(n as i64);
                    }
                }
            }
        }
    }
    Ok(())
}

fn profile(user: &Value, id: PlayerId) -> Result<(Value, crate::model::PlayerInfo), ApiError> {
    if user.as_object().is_some_and(|o| o.is_empty()) {
        return Err(ApiError::NotFound);
    }
    if user.get("id").and_then(Value::as_u64) != Some(id.get()) {
        return Err(ApiError::Decode("主源玩家 ID 不匹配".into()));
    }
    let mut info = json!({});
    for (from, to) in [
        ("id", "id"),
        ("name", "name"),
        ("steamId", "steamId"),
        ("lvl", "level"),
        ("rt", "rating"),
        ("rk", "rank"),
        ("rtgms", "ratingGames"),
    ] {
        if let Some(v) = user.get(from).filter(|v| !v.is_null()) {
            info[to] = v.clone();
        }
    }
    // Reject wrong field types before accepting the upstream as a successful profile.
    let identity =
        serde_json::from_value(info.clone()).map_err(|e| ApiError::Decode(e.to_string()))?;
    Ok((json!({"info": info}), identity))
}

fn statistics(value: &Value) -> Value {
    let mut stats = json!({});
    // Empty mode objects mean unavailable, not zero. Map only observed integer counters.
    for (mode, suffix) in [("Rating", "Rt"), ("Custom", "Ct"), ("Skirmish", "Sk")] {
        for (from, to) in [
            ("fightsCount", "fightsCount"),
            ("winsCount", "winCount"),
            ("losesCount", "lossCount"),
            ("leavesCount", "leaveCount"),
            ("killsCount", "unitsKilledCount"),
            ("deathsCount", "unitsLostCount"),
            ("totalMatchTimeSec", "matchDurationTimeSec"),
        ] {
            if let Some(n) = value["statisticByLobbyType"][mode][from].as_i64() {
                stats[format!("{to}{suffix}")] = json!(n);
            }
        }
    }
    for (from, to) in [
        ("experienceCount", "expCount"),
        ("level", "levelCount"),
        ("killsFriendlyFireCount", "unitsKilledFriendlyFireCount"),
        ("deathsByFriendlyFireCount", "unitsLostFriendlyFireCount"),
        ("capturedZonesCount", "zoneCapturedCount"),
        ("supplyPointsConsumed", "supplyPtsConsumed"),
        ("supplyCapturedCount", "supplyCapturedCount"),
        ("supplyCapturedByEnemyCount", "supplyCapturedByEnemyCount"),
    ] {
        if let Some(n) = value[from].as_i64() {
            stats[to] = json!(n);
        }
    }
    // updateDate is a response-generation time, not a verified snapshot timestamp.
    stats
}

impl BatraceClient {
    pub(super) async fn fetch_at<T: DeserializeOwned>(
        &self,
        source: EndpointSource,
        base: &str,
        endpoint: &'static str,
        path: &str,
        timeout: Option<Duration>,
    ) -> Result<Fetched<T>, ApiError> {
        self.fetch_parsed(source, base, endpoint, path, timeout, |raw| {
            serde_json::from_str(raw).map_err(|e| ApiError::Decode(e.to_string()))
        })
        .await
    }

    async fn fetch_parsed<T>(
        &self,
        source: EndpointSource,
        base: &str,
        endpoint: &'static str,
        path: &str,
        timeout: Option<Duration>,
        parse: impl Fn(&str) -> Result<T, ApiError>,
    ) -> Result<Fetched<T>, ApiError> {
        let url = format!("{}{path}", base.trim_end_matches('/'));
        let ttl = match endpoint {
            "match" => 24 * 3600,
            "players.info" if source == EndpointSource::Batrace => 15 * 60,
            "players.stats" => 15 * 60,
            "units" | "specializations" => 24 * 3600,
            _ => 60,
        };
        let slot = if self.upstream.is_some() {
            let lookup = self.shared.lock().expect("request state").lookup(&url);
            match lookup {
                Lookup::Hit(raw) => {
                    return Ok(Fetched {
                        data: parse(&raw)?,
                        raw: (*raw).clone(),
                    });
                }
                Lookup::Pending(slot) => Some(slot),
            }
        } else {
            None
        };
        let mut pending = match &slot {
            Some(slot) => Some(slot.lock().await),
            None => None,
        };
        if let Some(raw) = pending.as_deref().and_then(Option::as_ref) {
            return Ok(Fetched {
                data: parse(raw)?,
                raw: (**raw).clone(),
            });
        }
        let raw = self
            .read_raw(source, endpoint, &url, timeout.unwrap_or(self.timeout))
            .await?;
        let data = parse(&raw)?;
        if let (Some(slot), Some(guard)) = (&slot, &mut pending) {
            let mut state = self.shared.lock().expect("request state");
            // Close admission before counting waiters. A lone caller can move a large body
            // straight to the archive without making a second copy.
            state.in_flight.remove(&url);
            if raw.len() <= MAX_CACHED_BYTES {
                let shared = Arc::new(raw.clone());
                state.remember(url, shared.clone(), Duration::from_secs(ttl));
                **guard = Some(shared);
            } else if Arc::strong_count(slot) > 1 {
                **guard = Some(Arc::new(raw.clone()));
            }
        }
        Ok(Fetched { raw, data })
    }

    fn cooldown(&self, source: EndpointSource, endpoint: &str) -> Option<(ApiError, Duration)> {
        let state = self.shared.lock().expect("request state");
        let now = Instant::now();
        let source = source.tag();
        [source, &format!("{source}:{endpoint}")]
            .into_iter()
            .find_map(|key| {
                let (until, err) = state.cooldowns.get(key)?;
                (*until > now).then(|| (err.clone(), *until - now))
            })
    }

    async fn read_raw(
        &self,
        source: EndpointSource,
        endpoint: &str,
        url: &str,
        timeout: Duration,
    ) -> Result<String, ApiError> {
        let result = async {
            tracing::debug!(endpoint, source = source.tag(), "API 请求开始");
            let deadline = Instant::now() + timeout;
            let read = || async {
                if let Some((error, _)) = self.cooldown(source, endpoint) {
                    return Err(error);
                }
                let remaining = deadline
                    .checked_duration_since(Instant::now())
                    .ok_or(ApiError::Timeout)?;
                let request = self
                    .http
                    .get(url)
                    .timeout(remaining)
                    .build()
                    .map_err(transport_error)?;
                let sending = self.http.execute(request);
                let response = if let Some(observer) = &self.request_observer {
                    let origin = source.data_source();
                    observer.record_attempt(origin);
                    HTTP_ATTEMPT
                        .scope((observer.clone(), origin), sending)
                        .await
                } else {
                    sending.await
                }
                .map_err(transport_error)?;
                let is_json = response
                    .headers()
                    .get(CONTENT_TYPE)
                    .and_then(|h| h.to_str().ok())
                    .is_some_and(|h| h.to_ascii_lowercase().contains("json"));
                let status = response.status();
                let error = if !status.is_success() {
                    if self.upstream.is_some()
                        && source == EndpointSource::Batrace
                        && status == StatusCode::NOT_FOUND
                        && !is_json
                    {
                        Some(ApiError::Server { status: 404 })
                    } else {
                        Some(status_error(status, &response))
                    }
                } else if !is_json {
                    Some(ApiError::Challenge)
                } else {
                    None
                };
                if let Some(err) = error {
                    self.record_failure(source, endpoint, &err);
                    return Err(err);
                }
                response.text().await.map_err(transport_error)
            };
            match read().await {
                Err(ApiError::Network(_))
                    if deadline.saturating_duration_since(Instant::now())
                        > Duration::from_millis(250) =>
                {
                    tracing::debug!(endpoint, source = source.tag(), "连接中断，重试一次");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    read().await
                }
                result => result,
            }
        }
        .await;
        if let Err(err) = &result {
            tracing::debug!(endpoint, source = source.tag(), error = %err, "API 请求失败");
        }
        result
    }

    fn record_failure(&self, source: EndpointSource, endpoint: &str, err: &ApiError) {
        let delay = if let ApiError::RateLimited { retry_after } = err {
            Some(
                retry_after
                    .unwrap_or(Duration::from_secs(30))
                    .max(Duration::from_secs(30)),
            )
        } else if self.upstream.is_some()
            && matches!(
                err,
                ApiError::Rejected { .. } | ApiError::Challenge | ApiError::Server { .. }
            )
        {
            Some(Duration::from_secs(60))
        } else {
            None
        };
        if let Some(delay) = delay {
            let source = source.tag();
            let key = if matches!(err, ApiError::RateLimited { .. }) {
                source
            } else {
                &format!("{source}:{endpoint}")
            };
            let mut state = self.shared.lock().expect("request state");
            let until = Instant::now() + delay;
            if state.cooldowns.get(key).is_none_or(|(old, _)| *old < until) {
                state.cooldowns.insert(key.into(), (until, err.clone()));
            }
        }
    }

    pub async fn recent_fights(&self, id: PlayerId) -> Result<Vec<MatchId>, ApiError> {
        let upstream = self
            .upstream
            .as_ref()
            .ok_or_else(|| ApiError::Config("未配置 STB 数据源".into()))?;
        let raw = self
            .fetch_at::<Vec<String>>(
                GAME_API,
                &upstream.api_url,
                "players.recent",
                &format!("/user/{id}/last_fights"),
                Some(self.player_info_timeout),
            )
            .await?;
        let mut seen = std::collections::BTreeSet::new();
        Ok(raw
            .data
            .iter()
            .filter_map(|s| s.trim().parse::<MatchId>().ok())
            .filter(|id| id.0 > 0 && seen.insert(*id))
            .collect())
    }

    pub(super) async fn combined_player(
        &self,
        id: PlayerId,
        on_identity: impl FnOnce(crate::model::PlayerInfo),
    ) -> Result<Fetched<PlayerInfoResponse>, ApiError> {
        let upstream = self.upstream.as_ref().expect("upstream enabled");
        let (user, (mut primary, identity)) = self
            .fetch_parsed(
                GAME_API,
                &upstream.api_url,
                "players.info",
                &format!("/user/{id}"),
                Some(self.player_info_timeout),
                |raw| {
                    let user =
                        serde_json::from_str(raw).map_err(|e| ApiError::Decode(e.to_string()))?;
                    let primary = profile(&user, id)?;
                    Ok((user, primary))
                },
            )
            .await?
            .data;
        on_identity(identity);
        let stats_path = user.get("marketId").and_then(Value::as_str).map(|market| {
            let mut url = reqwest::Url::parse("https://localhost").expect("static URL");
            url.path_segments_mut()
                .expect("base URL")
                .extend(["statistic", "personal", market]);
            url.path().to_owned()
        });
        let stats_request = async {
            match stats_path {
                Some(path) => self
                    .fetch_at::<Value>(
                        GAME_API,
                        &upstream.api_url,
                        "players.stats",
                        &path,
                        Some(self.player_info_timeout),
                    )
                    .await
                    .ok(),
                None => None,
            }
        };
        let (recent, stats) = tokio::join!(self.recent_fights(id), stats_request);
        if let Some(stats) = stats {
            primary["statInfo"] = statistics(&stats.data);
        }
        if let Ok(recent) = recent {
            primary["last_fights_data"] =
                json!(recent.iter().map(ToString::to_string).collect::<Vec<_>>());
        }
        decode(primary)
    }

    pub(super) async fn combined_report(
        &self,
        id: MatchId,
    ) -> Result<Fetched<MatchInfo>, ApiError> {
        let upstream = self.upstream.as_ref().expect("upstream enabled");
        let primary = self
            .fetch_parsed(
                EndpointSource::GameReports,
                &upstream.reports_url,
                "match",
                &format!("/fights/fight_{id}.json"),
                None,
                |raw| {
                    let mut value =
                        serde_json::from_str(raw).map_err(|e| ApiError::Decode(e.to_string()))?;
                    normalize_report(&mut value)?;
                    let info: MatchInfo = serde_json::from_value(value.clone())
                        .map_err(|e| ApiError::Decode(e.to_string()))?;
                    if info.is_empty() {
                        return Err(ApiError::NotFound);
                    }
                    Ok((info, value))
                },
            )
            .await;
        let (data, value) = primary?.data;
        Ok(Fetched {
            data,
            raw: json!({"matchInfo": value}).to_string(),
        })
    }

    fn with_cooldowns(&self, mut rows: Vec<SourceCheck>) -> Vec<SourceCheck> {
        for row in &mut rows {
            if let Some((error, remaining)) = self.cooldown(row.source, row.endpoint) {
                row.available = false;
                row.message = error.to_string();
                row.retry_after_secs =
                    Some(remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0));
            }
        }
        rows
    }

    /// Manual, endpoint-specific checks. Fresh requests, shared 30s cooldown between button presses.
    /// A report object may expire: its absence is shown as a sample failure, not a global outage.
    pub async fn check_sources(&self) -> Vec<SourceCheck> {
        let mut last = self.checks.lock().await;
        if let Some((at, checks)) = &*last
            && at.elapsed() < Duration::from_secs(30)
        {
            return self.with_cooldowns(checks.clone());
        }
        let mut targets = Vec::new();
        if let Some(upstream) = &self.upstream {
            let api = upstream.api_url.trim_end_matches('/');
            let reports = upstream.reports_url.trim_end_matches('/');
            targets.extend([
                (
                    "主源 · 玩家资料",
                    GAME_API,
                    "players.info",
                    format!("{api}/user/367171"),
                ),
                (
                    "主源 · 战报样本",
                    EndpointSource::GameReports,
                    "match",
                    format!("{reports}/fights/fight_9845804.json"),
                ),
                (
                    "主源 · 近期对局",
                    GAME_API,
                    "players.recent",
                    format!("{api}/user/367171/last_fights"),
                ),
            ]);
        }
        let base = &self.base_url;
        targets.extend([
            (
                "BATrace · 社区标记",
                EndpointSource::Batrace,
                "players.trace",
                format!("{base}/api/players/367171/trace"),
            ),
            (
                "BATrace · 昵称搜索",
                EndpointSource::Batrace,
                "players.search",
                format!("{base}/api/players/search?q=JohnLemon&limit=1"),
            ),
        ]);
        let mut jobs = tokio::task::JoinSet::new();
        for (index, (name, source, endpoint, url)) in targets.into_iter().enumerate() {
            let client = self.clone();
            jobs.spawn(async move {
                let started = Instant::now();
                let result = async {
                    let raw = client
                        .read_raw(source, endpoint, &url, Duration::from_secs(8))
                        .await?;
                    let mut value: Value = serde_json::from_str(&raw)
                        .map_err(|_| ApiError::Decode("返回内容不是有效 JSON".into()))?;
                    let valid = match endpoint {
                        "players.info" => profile(&value, PlayerId(367171)).is_ok(),
                        "match" => {
                            normalize_report(&mut value).is_ok()
                                && decode::<MatchInfo>(value.clone())
                                    .is_ok_and(|r| !r.data.is_empty())
                        }
                        "players.trace" => {
                            value.get("traceCount").and_then(Value::as_u64).is_some()
                        }
                        "players.search" => value.get("players").is_some_and(Value::is_array),
                        "players.recent" => {
                            serde_json::from_value::<Vec<String>>(value).is_ok_and(|ids| {
                                ids.iter().all(|id| {
                                    id.trim().parse::<MatchId>().is_ok_and(|mid| mid.0 > 0)
                                })
                            })
                        }
                        _ => false,
                    };
                    if valid {
                        Ok(())
                    } else {
                        Err(ApiError::Decode("响应缺少所需数据".into()))
                    }
                }
                .await;
                (
                    index,
                    SourceCheck {
                        name: name.into(),
                        available: result.is_ok(),
                        message: match result {
                            Ok(()) => "样本查询成功".into(),
                            Err(ApiError::NotFound) if endpoint == "match" => {
                                "样本战报不存在或已过期，服务状态未确认".into()
                            }
                            Err(ApiError::NotFound) => "接口返回 HTTP 404，未通过样本检查".into(),
                            Err(e) => e.to_string(),
                        },
                        source,
                        endpoint,
                        retry_after_secs: None,
                        latency_ms: started.elapsed().as_millis() as u64,
                        checked_at: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                    },
                )
            });
        }
        let mut checks = Vec::new();
        while let Some(Ok(row)) = jobs.join_next().await {
            checks.push(row);
        }
        checks.sort_by_key(|(index, _)| *index);
        let checks: Vec<_> = checks.into_iter().map(|(_, row)| row).collect();
        *last = Some((Instant::now(), checks.clone()));
        self.with_cooldowns(checks)
    }
}
