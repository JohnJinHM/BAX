use bax_core::{ApiSource, Timestamp};
use bax_store::{ApiRequestCounts, ApiRequestStore};

#[test]
fn recent_request_counts_survive_reopen_and_expire_at_the_rolling_cutoff() {
    let dir = tempfile::tempdir().expect("临时目录");
    let path = dir.path().join("cache").join("api-requests.db");
    {
        let mut store = ApiRequestStore::open(&path).expect("打开计数库");
        for (source, millis) in [
            (ApiSource::Stb, 999),
            (ApiSource::Batrace, 1000),
            (ApiSource::Stb, 1001),
            (ApiSource::Stb, 1001),
            (ApiSource::Batrace, 86_401_000),
        ] {
            store
                .record(source, Timestamp::from_millis(millis))
                .expect("记录请求");
        }
    }
    let store = ApiRequestStore::open(&path).expect("重开计数库");
    assert_eq!(
        store
            .counts(Timestamp::from_millis(86_401_000))
            .expect("读取最近一天的计数"),
        ApiRequestCounts {
            stb: 2,
            batrace: 1,
            total: 3,
        }
    );
    assert_eq!(
        store
            .counts(Timestamp::from_millis(172_801_000))
            .expect("读取下一天的计数"),
        ApiRequestCounts::default()
    );
}
