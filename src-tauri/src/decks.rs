//! 卡组按原始文件备份。只有实时进入对局才轮换，补读、回放和重连保留旧包。
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, ensure};
use bax_core::{Connection, MatchId, Phase, Team};
use bax_engine::Snapshot;
use chrono::Local;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Window};
use tempfile::NamedTempFile;
use tokio::sync::watch;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::app::{AppState, MAIN_LABEL, reveal_in_explorer};

const LAST: &str = "-上一局卡包.zip";
const MAX_DECK: u64 = 2 * 1024 * 1024;
const MAX_TOTAL: u64 = 64 * 1024 * 1024;
const MAX_FILES: usize = 2048;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEvent {
    match_id: MatchId,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    List,
    Open {
        side: Side,
    },
    Backup {
        files: Vec<Entry>,
        name: String,
    },
    Restore {
        file: Entry,
    },
    Rename {
        side: Side,
        file: Entry,
        name: String,
    },
    Trash {
        side: Side,
        files: Vec<Entry>,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Decks,
    Backups,
}

impl Side {
    fn extension(self) -> &'static str {
        match self {
            Self::Decks => "dek",
            Self::Backups => "zip",
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    decks: Vec<Entry>,
    backups: Vec<Entry>,
    decks_dir: PathBuf,
    backups_dir: PathBuf,
    saved: Option<String>,
    restored: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    name: String,
    modified: u64,
    #[serde(skip_deserializing)]
    automatic: bool,
}

fn username(snapshot: &Snapshot) -> String {
    let player = snapshot
        .current
        .as_ref()
        .and_then(|m| m.players.iter().find(|p| p.is_self));
    let name = snapshot
        .persona
        .as_deref()
        .or_else(|| player.and_then(|p| p.log_name.as_deref().or(p.name.as_deref())))
        .unwrap_or("")
        .trim();
    if name.is_empty() {
        return snapshot
            .self_id
            .map_or_else(|| "未知玩家".into(), |id| id.to_string());
    }
    name.chars()
        .take(60)
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

#[derive(Default)]
struct Rotation {
    ready: bool,
    last: Option<MatchId>,
}

impl Rotation {
    fn enter(&mut self, snapshot: &Snapshot) -> Option<MatchId> {
        let live =
            snapshot.log.ready && snapshot.log.selected_file.is_none() && snapshot.replay.is_none();
        let was_live = std::mem::replace(&mut self.ready, live);
        let m = snapshot.current.as_ref()?;
        if !live
            || matches!(m.phase, Phase::WaitingRoom | Phase::Ended)
            || self.last == Some(m.match_id)
        {
            return None;
        }
        // 首个就绪快照可能只是在补读一场未正常结束的旧比赛。
        self.last = Some(m.match_id);
        (was_live
            && !m.rejoined
            && m.connection == Connection::Connected
            && m.self_team != Some(Team::Spectators))
        .then_some(m.match_id)
    }
}

pub fn start(app: AppHandle, mut snapshots: watch::Receiver<Arc<Snapshot>>) {
    let mut rotation = Rotation::default();
    rotation.enter(&snapshots.borrow_and_update());
    tauri::async_runtime::spawn(async move {
        while snapshots.changed().await.is_ok() {
            let snapshot = snapshots.borrow_and_update().clone();
            let Some(match_id) = rotation.enter(&snapshot) else {
                continue;
            };
            let user = username(&snapshot);
            let result = tauri::async_runtime::spawn_blocking(move || {
                with_folder(|folder| folder.rotate(&user))
            })
            .await;
            let error = match result {
                Ok(Ok(_)) => None,
                Ok(Err(err)) => Some(err.to_string()),
                Err(err) => Some(err.to_string()),
            };
            if let Some(reason) = &error {
                tracing::warn!(%match_id, %reason, "卡组自动备份失败");
            }
            app.state::<AppState>().update_status(&app, |s| {
                s.deck_backup = Some(BackupEvent { match_id, error });
            });
        }
    });
}

#[tauri::command]
pub async fn deck_backups(window: Window, action: Action) -> Result<Listing, String> {
    if window.label() != MAIN_LABEL {
        return Err("请在主窗口的卡组备份页操作".into());
    }
    let user = username(&window.state::<AppState>().engine.snapshot());
    tauri::async_runtime::spawn_blocking(move || with_folder(|folder| folder.run(action, &user)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn with_folder<T>(operation: impl FnOnce(&Folder) -> Result<T>) -> Result<T> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let home = std::env::var_os("USERPROFILE").context("未找到游戏卡组目录")?;
    operation(&Folder::locate(Path::new(&home))?)
}

struct Folder {
    decks: PathBuf,
    backups: PathBuf,
}

fn files(dir: &Path, extension: &str) -> Result<Vec<String>> {
    if !dir.try_exists()? {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            names.push(
                entry
                    .file_name()
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("文件名无效"))?,
            );
        }
    }
    Ok(names)
}

fn valid_name(name: &str, extension: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !stem.is_empty()
        && name.encode_utf16().count() <= 255
        && !name
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        && !matches!(stem.as_str(), "CON" | "AUX" | "PRN" | "NUL")
        && !["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        })
        && Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

fn destination(input: &str, side: Side) -> Result<String> {
    let input = input.trim();
    let ext = side.extension();
    let name = if Path::new(input)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        input.to_owned()
    } else {
        format!("{input}.{ext}")
    };
    ensure!(valid_name(&name, ext), "文件名无效");
    ensure!(
        !name.to_ascii_lowercase().ends_with(LAST),
        "此名称保留给自动备份，请换一个名称。"
    );
    Ok(name)
}

fn modified(path: &Path) -> Result<u64> {
    let meta = path.symlink_metadata()?;
    ensure!(meta.is_file(), "文件名无效");
    Ok(meta
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64)
}

// 只检查游戏文件头和大小，按原字节保存，不解析或转换卡组。
fn read_deck(reader: impl Read, total: &mut u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    reader.take(MAX_DECK + 1).read_to_end(&mut data)?;
    *total += data.len() as u64;
    ensure!(
        data.len() as u64 <= MAX_DECK && *total <= MAX_TOTAL,
        "卡包超过大小限制"
    );
    ensure!(
        data.starts_with(b"fhk3s0g3") && data.len() >= 40 && data.len() % 16 == 8,
        "卡组文件无效或不完整"
    );
    Ok(data)
}

impl Folder {
    fn locate(home: &Path) -> Result<Self> {
        // Explorer 会把混用斜杠的目录参数解析成“文档”。逐段构建原生路径。
        let root = home.join("AppData").join("LocalLow");
        let studio = root.join("SteelBalalaikaStudio");
        let folders = [
            studio.join("BrokenArrow"),
            root.join("BrokenArrow"),
            studio.join("BrokenArrowBeta"),
            studio.join("BrokenArrow 2"),
        ];
        let base = folders
            .iter()
            .find(|path| path.join("Decks").is_dir())
            .or_else(|| {
                folders
                    .iter()
                    .find(|path| path.join("DeckBackups").is_dir())
            })
            .context("未找到游戏卡组目录")?;
        Ok(Self::new(base))
    }

    fn new(base: &Path) -> Self {
        Self {
            decks: base.join("Decks"),
            backups: base.join("DeckBackups"),
        }
    }

    fn dir(&self, side: Side) -> &Path {
        match side {
            Side::Decks => &self.decks,
            Side::Backups => &self.backups,
        }
    }

    fn entries(&self, side: Side) -> Result<Vec<Entry>> {
        let dir = self.dir(side);
        let mut entries = Vec::new();
        for name in files(dir, side.extension())? {
            entries.push(Entry {
                modified: modified(&dir.join(&name))?,
                automatic: side == Side::Backups && self.automatic(&name),
                name,
            });
        }
        entries.sort_by_key(|p| std::cmp::Reverse((p.automatic, p.modified)));
        Ok(entries)
    }

    // 重新核对确认框中的文件，避免在换号、自动轮换或游戏写盘后操作另一份内容。
    fn checked(&self, side: Side, selected: &[Entry]) -> Result<Vec<PathBuf>> {
        ensure!(!selected.is_empty(), "请先选择文件。");
        let dir = self.dir(side);
        let mut current: HashSet<_> = files(dir, side.extension())?.into_iter().collect();
        selected
            .iter()
            .map(|entry| {
                ensure!(valid_name(&entry.name, side.extension()), "文件名无效");
                let path = dir.join(&entry.name);
                ensure!(
                    current.remove(&entry.name) && modified(&path)? == entry.modified,
                    "文件已变化，请刷新后重新选择。"
                );
                Ok(path)
            })
            .collect()
    }

    fn run(&self, action: Action, user: &str) -> Result<Listing> {
        let mut saved = None;
        let mut restored = 0;
        match action {
            Action::List => {}
            Action::Open { side } => {
                let dir = self.dir(side);
                fs::create_dir_all(dir)?;
                reveal_in_explorer(dir, false)?;
            }
            Action::Backup { files, name } => {
                self.checked(Side::Decks, &files)?;
                let name = if name.trim().is_empty() {
                    format!(
                        "{user}-手动备份-{}.zip",
                        Local::now().format("%Y%m%d-%H%M%S-%3f")
                    )
                } else {
                    destination(&name, Side::Backups)?
                };
                let names = files.into_iter().map(|f| f.name).collect();
                saved = Some(self.save(name, names, false)?);
            }
            Action::Restore { file } => {
                self.checked(Side::Backups, std::slice::from_ref(&file))?;
                restored = self.restore(&file.name)?;
            }
            Action::Rename { side, file, name } => {
                self.checked(side, std::slice::from_ref(&file))?;
                let name = destination(&name, side)?;
                let source = self.dir(side).join(&file.name);
                let target = self.dir(side).join(&name);
                ensure!(!target.try_exists()?, "已存在同名文件，请换一个名称。");
                #[cfg(windows)]
                crate::win32::rename_file(&source, &target)?;
                #[cfg(not(windows))]
                fs::rename(source, target)?;
                saved = Some(name);
            }
            Action::Trash { side, files } => {
                let paths = self.checked(side, &files)?;
                #[cfg(windows)]
                crate::win32::recycle_files(&paths)?;
                #[cfg(not(windows))]
                {
                    let _ = paths;
                    anyhow::bail!("当前系统不支持回收站。");
                }
            }
        }
        Ok(Listing {
            decks: self.entries(Side::Decks)?,
            backups: self.entries(Side::Backups)?,
            decks_dir: self.decks.clone(),
            backups_dir: self.backups.clone(),
            saved,
            restored,
        })
    }

    // 旧辅助程序的包和手动包也在这个目录。只轮换 BAX 自己标记的自动包。
    fn automatic(&self, name: &str) -> bool {
        name.ends_with(LAST)
            && File::open(self.backups.join(name))
                .ok()
                .and_then(|f| ZipArchive::new(f).ok())
                .is_some_and(|z| z.comment() == format!("BAX:auto:{name}").as_bytes())
    }

    fn rotate(&self, user: &str) -> Result<String> {
        self.save(format!("{user}{LAST}"), files(&self.decks, "dek")?, true)
    }

    fn save(&self, name: String, decks: Vec<String>, automatic: bool) -> Result<String> {
        ensure!(!decks.is_empty(), "没有可备份的卡组");
        ensure!(decks.len() <= MAX_FILES, "卡包超过大小限制");
        ensure!(valid_name(&name, "zip"), "文件名无效");
        fs::create_dir_all(&self.backups)?;
        let dest = self.backups.join(&name);
        ensure!(
            automatic || !dest.try_exists()?,
            "已存在同名文件，请换一个名称。"
        );
        let mut temp = NamedTempFile::new_in(&self.backups)?;
        let mut zip = ZipWriter::new(&mut temp);
        if automatic {
            zip.set_comment(format!("BAX:auto:{name}"));
        }
        let mut total = 0;
        for file in decks {
            ensure!(valid_name(&file, "dek"), "文件名无效");
            let data = read_deck(File::open(self.decks.join(&file))?, &mut total)?;
            zip.start_file(file, SimpleFileOptions::default())?;
            zip.write_all(&data)?;
        }
        zip.finish()?;
        temp.as_file().sync_all()?;
        if automatic && self.automatic(&name) {
            temp.persist(&dest)?;
        } else {
            temp.persist_noclobber(&dest)?;
        }
        if automatic {
            for old in files(&self.backups, "zip")? {
                if old != name && self.automatic(&old) {
                    fs::remove_file(self.backups.join(old))?;
                }
            }
        }
        Ok(name)
    }

    fn restore(&self, name: &str) -> Result<usize> {
        ensure!(valid_name(name, "zip"), "文件名无效");
        let package = self.backups.join(name);
        let meta = package.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= MAX_TOTAL + 2 * MAX_DECK,
            "卡包无效或过大"
        );
        let mut zip = ZipArchive::new(File::open(package)?)?;
        ensure!((1..=MAX_FILES).contains(&zip.len()), "卡包为空或文件过多");
        // 整包校验、暂存后才替换；同名原文件暂留，写入失败时还原。
        let stage = tempfile::tempdir_in(self.backups.parent().context("未找到游戏卡组目录")?)?;
        let mut seen = HashSet::new();
        let mut total = 0;
        let mut staged = Vec::new();
        for i in 0..zip.len() {
            let file = zip.by_index(i)?;
            let entry = file.name().to_owned();
            ensure!(
                file.is_file() && valid_name(&entry, "dek") && seen.insert(entry.to_lowercase()),
                "卡包包含无效或重名的卡组"
            );
            let data = read_deck(file, &mut total)?;
            let target = self.decks.join(&entry);
            let temp = stage.path().join(format!("{i}.new"));
            fs::write(&temp, data)?;
            let original = if target.try_exists()? {
                ensure!(target.symlink_metadata()?.is_file(), "卡组文件无效或不完整");
                let copy = stage.path().join(format!("{i}.old"));
                fs::copy(&target, &copy)?;
                Some(copy)
            } else {
                None
            };
            staged.push((temp, target, original));
        }
        fs::create_dir_all(&self.decks)?;
        for (i, (temp, target, _)) in staged.iter().enumerate() {
            if let Err(err) = fs::rename(temp, target) {
                for (_, dest, original) in staged[..i].iter().rev() {
                    let result = match original {
                        Some(copy) => fs::rename(copy, dest),
                        None => fs::remove_file(dest),
                    };
                    if result.is_err() {
                        anyhow::bail!("恢复未完成，原文件暂存于 {}", stage.keep().display());
                    }
                }
                return Err(err.into());
            }
        }
        Ok(staged.len())
    }
}

#[cfg(test)]
mod tests;
