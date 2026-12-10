//! Cross-check the publisher with the actual client decoder before publishing a patch.
#[path = "../src/updater/delta_codec.rs"]
mod delta_codec;

fn main() -> anyhow::Result<()> {
    let paths: Vec<_> = std::env::args_os().skip(1).collect();
    anyhow::ensure!(
        paths.len() == 3,
        "expected base executable, patch, target installer"
    );
    let base = std::fs::read(&paths[0])?;
    let patch = std::fs::read(&paths[1])?;
    let target = std::fs::read(&paths[2])?;
    anyhow::ensure!(target.len() <= 256 << 20, "target too large");
    anyhow::ensure!(
        delta_codec::apply(&base, &patch, target.len())? == target,
        "delta mismatch"
    );
    println!(
        "Delta round-trip OK: {} bytes -> {} bytes",
        patch.len(),
        target.len()
    );
    Ok(())
}
