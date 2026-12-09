//! 两个窗口共用一个 WebView2 配置目录；首次启动先检查目录，再进入原生窗口创建。
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};

#[cfg(windows)]
use {
    anyhow::Context,
    std::path::{Path, PathBuf},
    tauri::Manager,
};

#[cfg(windows)]
#[derive(Debug)]
struct Profile(PathBuf);

#[cfg(windows)]
fn prepare(path: &Path) -> anyhow::Result<PathBuf> {
    // BAX_DATA_DIR 可以相对工作目录；WebView2 的相对目录却以 EXE 为基准。
    let path = std::path::absolute(path)?;
    let check = || -> std::io::Result<()> {
        std::fs::create_dir_all(&path)?;
        // 已有目录也可能只读。探针使用随机文件名，关闭时立即删除。
        tempfile::NamedTempFile::new_in(&path)?.close()
    };
    check().with_context(|| format!("WebView2 数据目录无法写入：{}", path.display()))?;
    Ok(path)
}

#[cfg(windows)]
fn select_profile(
    explicit: Option<&Path>,
    default: Option<&Path>,
    data_dir: &Path,
) -> anyhow::Result<PathBuf> {
    if let Some(path) = explicit {
        // WebView2 总会优先使用环境变量；这个目录有问题时须报出原错。
        return prepare(path);
    }
    if let Some(path) = default {
        match prepare(path) {
            Ok(path) => return Ok(path),
            Err(err) => {
                tracing::warn!(error = %format!("{err:#}"), "改用 BAX 数据目录保存 WebView2 配置")
            }
        }
    }
    prepare(&data_dir.join("WebView2"))
}

#[cfg(windows)]
pub fn init(app: &AppHandle, data_dir: &Path) -> anyhow::Result<()> {
    let explicit = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let explicit = match explicit {
        Some(p) if p.is_relative() => Some(std::env::current_exe()?.with_file_name(p)),
        p => p,
    };
    let path = select_profile(
        explicit.as_deref(),
        app.path().app_local_data_dir().ok().as_deref(),
        data_dir,
    )?;
    tracing::info!(directory = %path.display(), "WebView2 数据目录就绪");
    app.manage(Profile(path));
    Ok(())
}

pub fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    page: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()));
    #[cfg(windows)]
    let builder = {
        let profile = app.state::<Profile>();
        tracing::info!(label, directory = %profile.0.display(), "创建 WebView2 窗口");
        builder.data_directory(profile.0.clone())
    };
    builder
}

#[cfg(all(windows, test))]
mod tests {
    use super::*;

    #[test]
    fn creates_and_reuses_the_standard_profile_on_first_launch() {
        let dir = tempfile::tempdir().expect("temp");
        let default = dir.path().join("local").join("com.bax.desktop");
        for _ in 0..2 {
            assert_eq!(
                select_profile(None, Some(&default), dir.path()).expect("profile"),
                default
            );
        }
        assert_eq!(
            std::fs::read_dir(default).expect("profile entries").count(),
            0
        );
    }

    #[test]
    fn inaccessible_default_falls_back_but_an_explicit_override_is_respected() {
        let dir = tempfile::tempdir().expect("temp");
        let blocked = dir.path().join("file");
        std::fs::write(&blocked, []).expect("file");
        let data = dir.path().join("portable-data");
        assert_eq!(
            select_profile(None, Some(&blocked), &data).expect("fallback"),
            data.join("WebView2")
        );
        let custom = dir.path().join("custom");
        assert_eq!(
            select_profile(Some(&custom), Some(&blocked), &data).expect("override"),
            custom
        );
        assert!(select_profile(Some(&blocked), Some(&custom), &data).is_err());
    }
}
