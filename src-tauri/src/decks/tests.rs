use super::*;
use bax_core::{ReplayMatch, Timestamp};
use bax_engine::{MatchMode, MatchView};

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

fn fixture() -> Result<(tempfile::TempDir, Folder)> {
    let tmp = tempfile::tempdir()?;
    let folder = Folder::new(tmp.path());
    fs::create_dir(&folder.decks)?;
    fs::create_dir(&folder.backups)?;
    Ok((tmp, folder))
}

fn deck(v: u8) -> Vec<u8> {
    [b"fhk3s0g3".as_slice(), &[v; 32]].concat()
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
    for (name, mark) in [("甲.dek", 1), ("乙.dek", 2), ("丙.dek", 3)] {
        fs::write(folder.decks.join(name), deck(mark))?;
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
    assert_eq!(folder.entries(Side::Backups)?.len(), 3);
    Ok(())
}

#[test]
fn file_actions_validate_names_collisions_and_stale_selections() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    fs::write(folder.decks.join("旧.dek"), deck(1))?;
    let file = folder.entries(Side::Decks)?.remove(0);
    fs::write(folder.decks.join("已有.dek"), deck(2))?;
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
    assert_eq!(fs::read(folder.decks.join("新名字.dek"))?, deck(1));
    assert_eq!(fs::read(folder.decks.join("已有.dek"))?, deck(2));
    assert!(!folder.decks.join("旧.dek").exists());
    Ok(())
}

#[test]
fn rotation_protects_manual_and_legacy_packages_and_roundtrips() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    let path = folder.decks.join("装甲组.dek");
    fs::write(&path, deck(1))?;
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
    fs::write(&path, deck(2))?;
    assert_eq!(folder.rotate("甲")?, first);
    let other = folder.decks.join("other.DEK");
    fs::write(&other, deck(3))?;
    assert_eq!(folder.restore(&manual)?, 1);
    assert_eq!(fs::read(&path)?, deck(1));
    assert_eq!(fs::read(&other)?, deck(3));
    assert_eq!(folder.restore(&first)?, 1);
    assert_eq!(fs::read(&path)?, deck(2));
    let next = folder.rotate("乙")?;
    assert!(!folder.backups.join(first).exists());
    assert!(folder.backups.join(manual).is_file());
    assert_eq!(fs::read(legacy)?, b"old");
    assert_eq!(folder.entries(Side::Backups)?.len(), 3);
    fs::remove_file(&other)?;
    assert_eq!(folder.restore(&next)?, 2);
    assert_eq!(fs::read(other)?, deck(3));
    Ok(())
}

#[test]
fn bad_or_missing_sources_never_replace_the_good_zip() -> Result<()> {
    let (_tmp, folder) = fixture()?;
    let path = folder.decks.join("a.dek");
    fs::write(&path, deck(1))?;
    let good = folder.backups.join(folder.rotate("玩家")?);
    let before = fs::read(&good)?;
    fs::write(&path, b"partial")?;
    assert!(folder.rotate("玩家").is_err());
    fs::remove_file(&path)?;
    assert!(folder.rotate("新号").is_err());
    assert_eq!(fs::read(good)?, before);
    fs::write(&path, deck(2))?;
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
    fs::write(&original, deck(1))?;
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
        zip.write_all(&deck(2))?;
        zip.start_file(bad, SimpleFileOptions::default())?;
        if bad != "broken.dek" {
            zip.write_all(&deck(3))?;
        }
        zip.finish()?;
        assert!(folder.restore("bad.zip").is_err(), "{bad}");
        assert_eq!(fs::read(&original)?, deck(1));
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
        zip.write_all(&deck(2))?;
    }
    zip.finish()?;
    let before = folder.decks.join("before.dek");
    let locked = folder.decks.join("locked.dek");
    fs::write(&before, deck(1))?;
    fs::write(&locked, deck(3))?;
    let guard = File::options().read(true).share_mode(1).open(&locked)?;
    assert!(folder.restore("old.zip").is_err());
    assert_eq!(fs::read(&before)?, deck(1));
    assert!(!folder.decks.join("new.dek").exists());
    assert_eq!(fs::read(&locked)?, deck(3));
    drop(guard);
    assert_eq!(folder.restore("old.zip")?, 3);
    assert_eq!(fs::read(&before)?, deck(2));
    Ok(())
}
