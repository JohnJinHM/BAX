use super::cache::{Cache, Package};
use super::delta_codec::apply;
use anyhow::{Result, ensure};
use semver::Version;
use serde::Deserialize;
use std::time::Duration;
use tauri_plugin_updater::Update;

#[derive(Debug, Deserialize)]
pub(super) struct Offer {
    from: Version,
    size: usize,
    output: usize,
    pub signature: String,
}

impl Offer {
    pub fn matching(update: &Update, current: &Version) -> Option<Self> {
        let offer: Self = serde_json::from_value(update.raw_json.get("deltaV1")?.clone()).ok()?;
        (offer.from == *current
            && (1..=128 << 20).contains(&offer.size)
            && (1..=256 << 20).contains(&offer.output)
            && !offer.signature.is_empty())
        .then_some(offer)
    }

    pub async fn stage(
        self,
        cache: Cache,
        mut p: Package,
        full_url: &reqwest::Url,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<Package> {
        // Derive the sibling asset from the full installer URL; metadata supplies no extra host.
        let name = format!("BAX_{}_x64-setup.exe.from-{}.bxd", p.version, self.from);
        let url = full_url.join(&name)?;
        let mut response = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()?
            .get(url)
            .send()
            .await?
            .error_for_status()?;
        let mut patch = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(chunk.len() <= self.size - patch.len(), "差分包超出声明大小");
            patch.extend_from_slice(&chunk);
            progress(patch.len(), self.size);
        }
        ensure!(patch.len() == self.size, "差分包不完整");
        tokio::task::spawn_blocking(move || {
            let base = std::fs::read(std::env::current_exe()?)?;
            let result = apply(&base, &patch, self.output)?;
            p.signature = self.signature;
            cache.stage(&p, &result)?;
            Ok(p)
        })
        .await?
    }
}
