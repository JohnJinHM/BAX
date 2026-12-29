use super::*;
use bax_core::{ReplayMatch, Team, Timestamp};
use bax_engine::{MatchMode, MatchView};

const SAMPLE: &[u8] = include_bytes!("../air/fixtures/sample.dek");

fn snapshot() -> Snapshot {
    Snapshot {
        revision: 1,
        log: Default::default(),
        persona: Some("玩家/甲".into()),
        game_version: None,
        self_id: None,
        api: Default::default(),
        reminders: vec![],
        alert: None,
        ui: Default::default(),
        archive: Default::default(),
        replay: None,
        current: Some(MatchView {
            labels: Default::default(),
            mode: MatchMode::Custom,
            match_id: MatchId(10),
            phase: Phase::Loading,
            connection: Connection::Connected,
            rejoined: false,
            map: None,
            scenario: None,
            deck: None,
            clock: None,
            discovered_at: Timestamp::from_millis(1),
            ended_at: None,
            self_team: None,
            roster_known: false,
            players: vec![],
            teams: vec![],
            connecting_names: vec![],
            pending_names: Default::default(),
            inferred_parties: vec![],
            inferred_teammates: vec![],
        }),
    }
}

#[test]
fn only_live_starts_rotate_once() {
    let mut rotation = Rotation::default();
    let mut s = snapshot();
    assert_eq!(username(&s), "玩家_甲");
    assert_eq!(rotation.enter(&s), None);
    s.log.ready = true;
    assert_eq!(rotation.enter(&s), None); // 首次补读
    s.current.as_mut().expect("比赛").self_team = Some(Team::Alpha);
    assert_eq!(rotation.enter(&s), None);
    let current = |s: &mut Snapshot, id, phase| {
        let m = s.current.as_mut().expect("比赛");
        m.match_id = MatchId(id);
        m.phase = phase;
    };
    current(&mut s, 11, Phase::WaitingRoom);
    assert_eq!(rotation.enter(&s), None);
    current(&mut s, 11, Phase::Loading);
    assert_eq!(rotation.enter(&s), Some(MatchId(11)));
    current(&mut s, 11, Phase::Deployment);
    assert_eq!(rotation.enter(&s), None);
    s.replay = Some(ReplayMatch {
        match_id: MatchId(12),
        map: None,
        players: vec![],
    });
    current(&mut s, 12, Phase::Loading);
    assert_eq!(rotation.enter(&s), None);
    s.replay = None;
    assert_eq!(rotation.enter(&s), None);
    current(&mut s, 13, Phase::InBattle);
    s.current.as_mut().expect("比赛").rejoined = true;
    assert_eq!(rotation.enter(&s), None);
    s.current.as_mut().expect("比赛").rejoined = false;
    current(&mut s, 14, Phase::Deployment);
    assert_eq!(rotation.enter(&s), Some(MatchId(14)));
    current(&mut s, 15, Phase::Loading);
    s.log.selected_file = Some("old.log".into());
    assert_eq!(rotation.enter(&s), None);
}

#[test]
fn wait_for_own_team_and_skip_spectators_even_if_roster_arrives_late() {
    let mut rotation = Rotation::default();
    let mut s = snapshot();
    s.log.ready = true;
    s.current.as_mut().expect("比赛").phase = Phase::WaitingRoom;
    assert_eq!(rotation.enter(&s), None);
    for (id, team) in [(11, Team::Spectators), (12, Team::Bravo)] {
        let m = s.current.as_mut().expect("比赛");
        m.match_id = MatchId(id);
        m.phase = Phase::Loading;
        m.self_team = None;
        assert_eq!(rotation.enter(&s), None);
        let m = s.current.as_mut().expect("比赛");
        m.roster_known = true;
        m.self_team = Some(team);
        assert_eq!(rotation.enter(&s), (id == 12).then_some(MatchId(12)));
        assert_eq!(rotation.enter(&s), None);
    }
}

fn fixture() -> Result<(tempfile::TempDir, Folder)> {
    let tmp = tempfile::tempdir()?;
    let folder = Folder::new(tmp.path());
    fs::create_dir(&folder.decks)?;
    fs::create_dir(&folder.backups)?;
    Ok((tmp, folder))
}

#[test]
fn explorer_uses_native_paths_and_prefers_live_decks() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("AppData").join("LocalLow");
    fs::create_dir_all(
        root.join("SteelBalalaikaStudio")
            .join("BrokenArrow")
            .join("DeckBackups"),
    )?;
    let game = root.join("BrokenArrow");
    fs::create_dir_all(game.join("Decks"))?;
    let folder = Folder::locate(tmp.path())?;
    assert_eq!(folder.decks, game.join("Decks"));
    assert_eq!(folder.backups, game.join("DeckBackups"));
    #[cfg(windows)]
    for dir in [&folder.decks, &folder.backups] {
        assert!(!dir.to_string_lossy().contains('/'));
    }
    Ok(())
}

#[test]
fn selected_files_only_and_renaming_an_auto_package_keeps_it() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    for name in ["甲.dek", "乙.dek", "丙.dek"] {
        fs::write(folder.decks.join(name), SAMPLE)?;
    }
    let auto = folder.rotate("甲")?;
    let listing = folder.run(Action::List, "甲")?;
    let selected = listing
        .decks
        .into_iter()
        .filter(|f| f.name != "乙.dek")
        .collect::<Vec<_>>();
    let make = || Action::Backup {
        files: selected.clone(),
        name: "排位包.zip".into(),
    };
    let result = folder.run(make(), "甲")?;
    assert_eq!(result.saved.as_deref(), Some("排位包.zip"));
    assert!(folder.run(make(), "甲").is_err());
    let zip = ZipArchive::new(File::open(folder.backups.join("排位包.zip"))?)?;
    assert_eq!(
        zip.file_names().collect::<HashSet<_>>(),
        HashSet::from(["甲.dek", "丙.dek"])
    );
    assert!(result.backups[0].automatic);
    let old = fs::read(folder.backups.join(&auto))?;
    folder.run(
        Action::Rename {
            side: Side::Backups,
            file: result.backups[0].clone(),
            name: "留存".into(),
        },
        "甲",
    )?;
    assert!(!folder.backups.join(&auto).exists());
    assert!(!folder.automatic("留存.zip"));
    folder.rotate("甲")?;
    folder.rotate("乙")?;
    assert_eq!(fs::read(folder.backups.join("留存.zip"))?, old);
    assert_eq!(folder.entries(Side::Backups)?.len(), 4);
    Ok(())
}

#[test]
fn file_actions_validate_names_collisions_and_stale_selections() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    fs::write(folder.decks.join("旧.dek"), SAMPLE)?;
    let file = folder.entries(Side::Decks)?.remove(0);
    fs::write(folder.decks.join("已有.dek"), b"existing")?;
    let rename = |name: &str| {
        folder.run(
            Action::Rename {
                side: Side::Decks,
                file: file.clone(),
                name: name.into(),
            },
            "甲",
        )
    };
    for invalid in ["已有", "../外部", r"..\外部", "NUL", "  ", "a:b"] {
        assert!(rename(invalid).is_err(), "{invalid}");
    }
    assert!(destination("甲-上一局卡包", Side::Backups).is_err());
    assert!(destination("甲-上上局卡包", Side::Backups).is_err());
    assert!(
        folder
            .checked(Side::Backups, std::slice::from_ref(&file))
            .is_err()
    );
    assert!(
        folder
            .checked(Side::Decks, &[file.clone(), file.clone()])
            .is_err()
    );
    let mut changed = file.clone();
    changed.modified += 1;
    assert!(folder.checked(Side::Decks, &[changed]).is_err());
    assert!(folder.checked(Side::Decks, &[]).is_err());
    assert_eq!(rename("新名字")?.saved.as_deref(), Some("新名字.dek"));
    assert_eq!(fs::read(folder.decks.join("新名字.dek"))?, SAMPLE);
    assert_eq!(fs::read(folder.decks.join("已有.dek"))?, b"existing");
    assert!(!folder.decks.join("旧.dek").exists());
    Ok(())
}

#[test]
fn rotation_protects_manual_and_legacy_packages_and_roundtrips() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    let path = folder.decks.join("装甲组.dek");
    fs::write(&path, SAMPLE)?;
    fs::write(folder.decks.join("notes.txt"), b"ignore")?;
    let legacy = folder.backups.join("上一局卡组包.zip");
    fs::write(&legacy, b"old")?;
    let first = folder.rotate("甲")?;
    assert_eq!(first, "甲-上一局卡包.zip");
    let manual = folder
        .run(
            Action::Backup {
                files: folder.entries(Side::Decks)?,
                name: String::new(),
            },
            "甲",
        )?
        .saved
        .expect("手动包");
    let other = folder.decks.join("other.DEK");
    fs::write(&other, SAMPLE)?;
    assert_eq!(folder.rotate("甲")?, first);
    fs::remove_file(&path)?;
    fs::write(&other, b"untouched")?;
    assert_eq!(folder.restore(&manual)?, 1);
    assert_eq!(fs::read(&path)?, SAMPLE);
    assert_eq!(fs::read(&other)?, b"untouched");
    fs::remove_file(&path)?;
    assert_eq!(folder.restore(&first)?, 2);
    assert_eq!(fs::read(&path)?, SAMPLE);
    assert_eq!(fs::read(&other)?, SAMPLE);
    let next = folder.rotate("乙")?;
    assert!(!folder.backups.join(first).exists());
    assert!(folder.backups.join(manual).is_file());
    assert_eq!(fs::read(legacy)?, b"old");
    assert_eq!(folder.entries(Side::Backups)?.len(), 4);
    fs::remove_file(&other)?;
    assert_eq!(folder.restore(&next)?, 2);
    assert_eq!(fs::read(other)?, SAMPLE);
    Ok(())
}

#[test]
fn truncated_deck_cannot_replace_a_good_backup_or_be_saved_manually() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    let path = folder.decks.join("A.dek");
    fs::write(&path, SAMPLE)?;
    let good = folder.backups.join(folder.rotate("甲")?);
    let before = fs::read(&good)?;
    fs::write(&path, &SAMPLE[..SAMPLE.len() - 16])?;
    assert!(folder.rotate("甲").is_err());
    let files = folder.entries(Side::Decks)?;
    assert!(
        folder
            .run(
                Action::Backup {
                    files,
                    name: "手动".into()
                },
                "甲"
            )
            .is_err()
    );
    assert_eq!(fs::read(good)?, before);
    assert_eq!(folder.entries(Side::Backups)?.len(), 1);
    Ok(())
}

#[test]
fn truncated_deck_in_valid_zip_cannot_overwrite_a_good_deck() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    let path = folder.decks.join("A.dek");
    fs::write(&path, SAMPLE)?;
    let mut zip = ZipWriter::new(File::create(folder.backups.join("partial.zip"))?);
    zip.start_file("A.dek", SimpleFileOptions::default())?;
    zip.write_all(&SAMPLE[..SAMPLE.len() - 16])?;
    zip.finish()?;
    assert!(folder.restore("partial.zip").is_err());
    assert_eq!(fs::read(path)?, SAMPLE);
    assert_eq!(folder.entries(Side::Backups)?.len(), 1);
    Ok(())
}

#[test]
fn rotation_retains_two_generations_and_rejects_foreign_previous_slot() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    fs::write(folder.decks.join("A.dek"), SAMPLE)?;
    let latest = folder.backups.join(folder.rotate("甲")?);
    let previous = folder.backups.join("甲-上上局卡包.zip");
    let first_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    File::options()
        .write(true)
        .open(&latest)?
        .set_modified(first_time)?;
    let first = fs::read(&latest)?;
    fs::write(folder.decks.join("B.dek"), SAMPLE)?;
    fs::write(&previous, b"foreign")?;
    assert!(folder.rotate("甲").is_err());
    assert_eq!(fs::read(&latest)?, first);
    assert_eq!(fs::read(&previous)?, b"foreign");
    fs::remove_file(&previous)?;
    folder.rotate("甲")?;
    assert_eq!(fs::read(&previous)?, first);
    assert_eq!(fs::metadata(&previous)?.modified()?, first_time);
    assert_eq!(folder.entries(Side::Backups)?[0].name, "甲-上一局卡包.zip");
    let second = fs::read(&latest)?;
    assert_ne!(second, first);
    fs::write(folder.decks.join("C.dek"), SAMPLE)?;
    folder.rotate("甲")?;
    assert_eq!(fs::read(previous)?, second);
    assert_eq!(ZipArchive::new(File::open(latest)?)?.len(), 3);
    assert_eq!(
        folder
            .entries(Side::Backups)?
            .iter()
            .filter(|e| e.automatic)
            .count(),
        2
    );
    Ok(())
}

#[test]
fn restore_preserves_only_overwritten_valid_decks_and_can_repair_a_damaged_one() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    for name in ["A.dek", "B.dek", "C.dek"] {
        fs::write(folder.decks.join(name), SAMPLE)?;
    }
    let package = folder.rotate("甲")?;
    fs::write(folder.decks.join("B.dek"), b"broken")?;
    fs::remove_file(folder.decks.join("C.dek"))?;
    fs::write(folder.decks.join("D.dek"), SAMPLE)?;
    assert_eq!(folder.restore(&package)?, 3);
    assert_eq!(fs::read(folder.decks.join("B.dek"))?, SAMPLE);
    let undo = folder
        .entries(Side::Backups)?
        .into_iter()
        .find(|f| !f.automatic)
        .context("应保留恢复前的卡组")?;
    let zip = ZipArchive::new(File::open(folder.backups.join(&undo.name))?)?;
    assert_eq!(zip.file_names().collect::<Vec<_>>(), ["A.dek"]);
    fs::remove_file(folder.decks.join("A.dek"))?;
    assert_eq!(folder.restore(&undo.name)?, 1);
    assert_eq!(fs::read(folder.decks.join("A.dek"))?, SAMPLE);
    Ok(())
}

#[test]
fn bad_or_missing_sources_never_replace_the_good_zip() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    let path = folder.decks.join("a.dek");
    fs::write(&path, SAMPLE)?;
    let good = folder.backups.join(folder.rotate("玩家")?);
    let before = fs::read(&good)?;
    fs::write(&path, b"partial")?;
    assert!(folder.rotate("玩家").is_err());
    fs::remove_file(&path)?;
    assert!(folder.rotate("新号").is_err());
    assert_eq!(fs::read(good)?, before);
    fs::write(&path, SAMPLE)?;
    let foreign = folder.backups.join("新号-上一局卡包.zip");
    fs::write(&foreign, b"foreign")?;
    assert!(folder.rotate("新号").is_err());
    assert_eq!(fs::read(foreign)?, b"foreign");
    Ok(())
}

#[test]
fn invalid_packages_do_not_partially_restore() -> Result<()> {
    let (tmp, folder) = fixture()?;
    let original = folder.decks.join("A.dek");
    fs::write(&original, b"original")?;
    assert!(folder.restore("../evil.zip").is_err());
    for bad in [
        "../evil.dek",
        r"..\evil.dek",
        r"C:\evil.dek",
        "CON.dek",
        "A.dek:evil.dek",
        "bad.exe",
        "a.DEK",
        "broken.dek",
    ] {
        let mut zip = ZipWriter::new(File::create(folder.backups.join("bad.zip"))?);
        zip.start_file("A.dek", SimpleFileOptions::default())?;
        zip.write_all(SAMPLE)?;
        zip.start_file(bad, SimpleFileOptions::default())?;
        if bad != "broken.dek" {
            zip.write_all(SAMPLE)?;
        }
        zip.finish()?;
        assert!(folder.restore("bad.zip").is_err(), "{bad}");
        assert_eq!(fs::read(&original)?, b"original");
        assert!(!tmp.path().join("evil.dek").exists());
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn locked_last_deck_rolls_back_overwrites_and_new_files() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let (_tmp, folder) = fixture()?;
    let mut zip = ZipWriter::new(File::create(folder.backups.join("old.zip"))?);
    for name in ["before.dek", "new.dek", "locked.dek"] {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(SAMPLE)?;
    }
    zip.finish()?;
    let before = folder.decks.join("before.dek");
    let locked = folder.decks.join("locked.dek");
    fs::write(&before, b"before")?;
    fs::write(&locked, b"locked")?;
    let guard = File::options().read(true).share_mode(1).open(&locked)?;
    assert!(folder.restore("old.zip").is_err());
    assert_eq!(fs::read(&before)?, b"before");
    assert!(!folder.decks.join("new.dek").exists());
    assert_eq!(fs::read(&locked)?, b"locked");
    drop(guard);
    assert_eq!(folder.restore("old.zip")?, 3);
    assert_eq!(fs::read(&before)?, SAMPLE);
    Ok(())
}
