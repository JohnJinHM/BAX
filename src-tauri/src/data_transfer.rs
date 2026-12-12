//! 长期库迁移。导出走 SQLite 在线备份；迁入在单实例检查之后、引擎打开数据库之前执行。
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use bax_engine::store_path;
use bax_store::Store;
use tauri::{Manager, Window};
use tempfile::NamedTempFile;

use crate::app::{AppState, MAIN_LABEL, reveal_in_explorer};

const PENDING: &str = "bax-import.pending";

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn export(dir: &Path, dest: &Path) -> Result<()> {
    snapshot(&store_path(dir), dest)
}

fn snapshot(source: &Path, dest: &Path) -> Result<()> {
    ensure!(!dest.try_exists()?, "目标文件已存在，请另选文件名");
    // 可能需要升级旧备份。结构迁移产生的副本和临时文件都留在暂存目录。
    let staging = tempfile::tempdir_in(dest.parent().context("请选择保存目录")?)?;
    let temp = NamedTempFile::new_in(staging.path())?;
    Store::open_read_only(source)?.backup_to(temp.path())?;
    Store::open(temp.path())?.finish_backup()?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(dest)?;
    Ok(())
}

fn relocate(root: &Path, current: &Path, dest: &Path) -> Result<()> {
    ensure!(
        dest.is_absolute() && fs::read_dir(dest)?.next().is_none(),
        "请选择一个空文件夹，原目录会保留"
    );
    export(current, &store_path(dest))?;
    bax_engine::save_data_dir(root, dest).context("已复制数据，切换存储路径失败")?;
    Ok(())
}

fn stage_import(dir: &Path, source: &Path) -> Result<()> {
    ensure!(
        source.canonicalize()? != store_path(dir).canonicalize()?,
        "请选择当前长期库以外的备份文件"
    );
    snapshot(source, &dir.join(PENDING))
}

pub(crate) fn apply_import(dir: &Path) -> Result<Option<PathBuf>> {
    let pending = dir.join(PENDING);
    if !pending.try_exists()? {
        return Ok(None);
    }
    // 先认领再执行，失败或异常退出时不在下次启动重复覆盖。
    let staging = tempfile::tempdir_in(dir)?;
    let copy = store_path(staging.path());
    fs::rename(pending, &copy)?;
    let incoming = Store::open_read_only(&copy)?;
    incoming.check_backup()?;
    let original = dir.join(format!("bax-before-import-{}.db", timestamp()));
    export(dir, &original).context("备份本机数据失败，已停止迁入")?;
    // SQLite 在目标库上用单个事务替换内容，保留失败回滚和 WAL 恢复语义。
    incoming.backup_to(&store_path(dir))?;
    Ok(Some(original))
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Open,
    Export,
    Import,
    Relocate,
}

#[tauri::command]
pub async fn data_transfer(
    window: Window,
    action: Action,
    english: bool,
) -> Result<Option<String>, String> {
    if window.label() != MAIN_LABEL {
        return Err("请在主窗口设置页操作".into());
    }
    tauri::async_runtime::spawn_blocking(move || transfer(window, action, english))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

#[cfg(windows)]
fn transfer(window: Window, action: Action, english: bool) -> Result<Option<String>> {
    use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
    static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = BUSY
        .try_lock()
        .map_err(|_| anyhow::anyhow!("正在处理数据，请稍候"))?;
    let app = window.app_handle();
    let dir = PathBuf::from(app.state::<AppState>().status().data_dir);
    let dialog = FileDialog::new().set_parent(&window);
    let db = || dialog.clone().add_filter("BAX (*.db)", &["db"]);
    let text = |zh: &'static str, en: &'static str| if english { en } else { zh };
    let (target, prompt) = match action {
        Action::Open => {
            reveal_in_explorer(&dir, false)?;
            return Ok(None);
        }
        Action::Export => {
            let Some(file) = db()
                .set_title(text("导出 BAX 数据", "Export BAX data"))
                .set_file_name(format!("BAX-{}.db", timestamp()))
                .save_file()
            else {
                return Ok(None);
            };
            export(&dir, &file)?;
            let _ = reveal_in_explorer(&file, true);
            return Ok(Some(file.display().to_string()));
        }
        Action::Import => (
            db().set_title(text("选择 BAX 备份", "Choose a BAX backup"))
                .pick_file(),
            text(
                "仅迁入可信备份。BAX 将重启，自动备份当前数据，再用此文件替换本机长期库。继续吗？",
                "Only use a trusted backup. BAX will restart, back up the current database, then replace it with this file. Continue?",
            ),
        ),
        Action::Relocate => (
            dialog
                .set_title(text("选择空文件夹", "Choose an empty folder"))
                .pick_folder(),
            text(
                "将长期库复制到此文件夹，随后重启并使用新路径。原目录会保留。继续吗？",
                "Copy your database to this folder and restart using the new location? The original folder will be kept.",
            ),
        ),
    };
    let Some(target) = target else {
        return Ok(None);
    };
    if MessageDialog::new()
        .set_parent(&window)
        .set_title("BAX")
        .set_description(format!("{prompt}\n\n{}", target.display()))
        .set_buttons(MessageButtons::YesNo)
        .show()
        != MessageDialogResult::Yes
    {
        return Ok(None);
    }
    ensure!(
        !crate::updater::match_active(app),
        "请在比赛或回放结束后迁移数据"
    );
    if matches!(action, Action::Import) {
        stage_import(&dir, &target)?;
    } else {
        let root = bax_engine::data_root().context("找不到原数据目录")?;
        relocate(&root, &dir, &target)?;
    }
    app.request_restart();
    Ok(None)
}

#[cfg(not(windows))]
fn transfer(_: Window, _: Action, _: bool) -> Result<Option<String>> {
    anyhow::bail!("数据迁移需要 Windows")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bax_core::{PlayerId, Timestamp};

    fn seed(dir: &Path, note: &str) -> Result<Store> {
        let mut store = Store::open(&store_path(dir))?;
        store.set_note(PlayerId(10), note, Timestamp::from_millis(123))?;
        Ok(store)
    }

    fn read(path: &Path) -> Result<String> {
        Ok(Store::open_read_only(path)?
            .note(PlayerId(10))?
            .expect("备注")
            .body)
    }

    #[test]
    fn export_includes_wal_and_import_is_one_shot_with_rollback_copy() -> Result<()> {
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let source = seed(a.path(), "新档案")?;
        let backup = a.path().join("export.db");
        export(a.path(), &backup)?;
        assert_eq!(read(&backup)?, "新档案");
        assert!(export(a.path(), &backup).is_err());
        drop(source);
        let old = seed(b.path(), "原档案")?;
        stage_import(b.path(), &backup)?;
        let live = store_path(b.path());
        assert_eq!(read(&live)?, "原档案");
        drop(old);
        let saved = apply_import(b.path())?.expect("自动备份");
        assert_eq!(read(&saved)?, "原档案");
        assert_eq!(read(&live)?, "新档案");
        assert!(apply_import(b.path())?.is_none());
        Ok(())
    }

    #[test]
    fn reject_unrelated_files_and_nonempty_targets_without_touching_live_data() -> Result<()> {
        let root = tempfile::tempdir()?;
        let target = tempfile::tempdir()?;
        let invalid = target.path().join("other.db");
        fs::write(&invalid, b"not a database")?;
        let _source = seed(root.path(), "保留")?;
        assert!(stage_import(root.path(), &invalid).is_err());
        assert!(apply_import(root.path())?.is_none());
        assert!(relocate(root.path(), root.path(), target.path()).is_err());
        assert_eq!(read(&store_path(root.path()))?, "保留");
        assert_eq!(fs::read(invalid)?, b"not a database");
        Ok(())
    }

    #[test]
    fn invalid_or_interrupted_import_never_replaces_the_current_database() -> Result<()> {
        let dir = tempfile::tempdir()?;
        drop(seed(dir.path(), "原档案")?);
        let live = store_path(dir.path());
        assert!(stage_import(dir.path(), &live).is_err());
        fs::write(dir.path().join(PENDING), b"interrupted transfer")?;
        assert!(apply_import(dir.path()).is_err());
        assert_eq!(read(&live)?, "原档案");
        assert!(apply_import(dir.path())?.is_none());
        Ok(())
    }

    #[test]
    fn custom_path_survives_restart_and_changes_without_chaining() -> Result<()> {
        let root = tempfile::tempdir()?;
        let first = tempfile::tempdir()?;
        let next = tempfile::tempdir()?;
        let _source = seed(root.path(), "第一次")?;
        relocate(root.path(), root.path(), first.path())?;
        assert_eq!(bax_engine::configured_data_dir(root.path())?, first.path());
        assert_eq!(read(&store_path(first.path()))?, "第一次");
        drop(seed(first.path(), "第二次")?);
        relocate(root.path(), first.path(), next.path())?;
        assert_eq!(bax_engine::configured_data_dir(root.path())?, next.path());
        assert_eq!(read(&store_path(next.path()))?, "第二次");
        assert_eq!(read(&store_path(root.path()))?, "第一次");
        drop(next);
        assert!(bax_engine::configured_data_dir(root.path()).is_err());
        Ok(())
    }
}
