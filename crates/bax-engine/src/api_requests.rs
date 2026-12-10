//! 记录 HTTP 尝试并向设置页提供本机计数。

use std::path::Path;
use std::sync::{Arc, Mutex};

use bax_batrace::client::RequestObserver;
use bax_core::ApiSource;
use bax_store::{ApiRequestCounts, ApiRequestStore};

use crate::{Clock, CommandError};

const UNAVAILABLE: &str = "请求计数暂不可用";

#[derive(Debug)]
pub(crate) struct RequestMeter {
    store: Option<Mutex<ApiRequestStore>>,
    clock: Arc<dyn Clock>,
}

impl RequestMeter {
    pub(crate) fn new(data_dir: &Path, clock: Arc<dyn Clock>) -> Self {
        let path = data_dir.join("cache").join("api-requests.db");
        let store = ApiRequestStore::open(&path)
            .inspect_err(|error| tracing::warn!(%error, "请求计数库打开失败"))
            .ok()
            .map(Mutex::new);
        Self { store, clock }
    }

    pub(crate) fn counts(&self) -> Result<ApiRequestCounts, CommandError> {
        let unavailable = || CommandError::Rejected(UNAVAILABLE.into());
        self.store
            .as_ref()
            .ok_or_else(unavailable)?
            .lock()
            .map_err(|_| unavailable())?
            .counts(self.clock.now())
            .inspect_err(|error| tracing::warn!(%error, "读取请求计数失败"))
            .map_err(|_| unavailable())
    }
}

impl RequestObserver for RequestMeter {
    fn record_attempt(&self, source: ApiSource) {
        if let Some(store) = &self.store
            && let Ok(mut store) = store.lock()
            && let Err(error) = store.record(source, self.clock.now())
        {
            tracing::warn!(%error, "记录请求次数失败");
        }
    }
}
