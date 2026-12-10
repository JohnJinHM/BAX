use std::sync::Arc;

use bax_core::Timestamp;
use bax_engine::{ApiRequestCounts, Engine, EngineConfig, ManualClock};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

#[tokio::test]
async fn engine_counts_api_requests_across_restarts() {
    let dir = tempfile::tempdir().expect("临时目录");
    let server = MockServer::start().await;
    Mock::given(path("/api/players/search"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "players": [], "count": 0
        })))
        .expect(1)
        .mount(&server)
        .await;
    let clock = Arc::new(ManualClock::new(Timestamp::from_secs(100)));
    let mut config = EngineConfig::new(dir.path());
    config.log_dir = Some(dir.path().to_path_buf());
    config.api.base_url = server.uri();
    config.api.upstream = None;
    let engine = Engine::start(config.clone(), clock.clone()).expect("首次启动");
    engine
        .search_batrace_players("Raven")
        .await
        .expect("查询玩家");
    engine.shutdown().await;

    let engine = Engine::start(config, clock.clone()).expect("重新启动");
    assert_eq!(
        engine.api_request_counts().await.expect("读取计数"),
        ApiRequestCounts {
            stb: 0,
            batrace: 1,
            total: 1,
        }
    );
    clock.advance_millis(86_400_000);
    assert_eq!(
        engine.api_request_counts().await.expect("读取过期后的计数"),
        ApiRequestCounts::default()
    );
    engine.shutdown().await;
}
