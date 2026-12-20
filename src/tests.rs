use super::{
    backup::{self, Kind},
    ini::{Document, GAME_SECTION},
    vault::{Action::*, RestoreMode::*, Tab::*, Vault},
};
use std::fs;
use std::io::{Read, Write};
use tempfile::tempdir;
const A: &str = r#"SavedMinimapMarks=(Name="A",CustomTag="Waypoint0",Location=(X=1,Y=2,Z=3),ID=0,MapName="Dragontopia_WP",bIsShowing=False)"#;
const B: &str = r#"SavedMinimapMarks=(Name="B",CustomTag="Waypoint1",Location=(X=4,Y=5,Z=6),ID=0,MapName="Dragontopia_WP",bIsShowing=True)"#;

#[test]
fn round_trip_move_copy_delete_and_persist() {
    let dir = tempdir().unwrap();
    let ini = dir.path().join("settings.ini");
    let original = format!(";x\r\n{GAME_SECTION}\r\nFoo=1\r\n{A}\r\n{B}\r\n[Other]\r\nBar=2");
    fs::write(&ini, &original).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(ini.clone()).unwrap();
    assert_eq!(v.apply(Current, Copy, &[0, 1]).unwrap().added, 2);
    assert_eq!(fs::read_to_string(&ini).unwrap(), original);
    assert!(!v.backups().exists());
    let r = v.apply(Current, Move, &[1]).unwrap();
    assert_eq!((r.added, r.duplicates, r.removed), (0, 1, 1));
    assert_eq!(fs::read_to_string(r.backup.unwrap()).unwrap(), original);
    assert_eq!(v.marks(Current).len(), 1);
    drop(v);
    let mut v = Vault::open(dir.path().into()).unwrap();
    assert_eq!(v.path.as_ref(), Some(&ini));
    assert_eq!(v.marks(Collected).len(), 2);
    assert_eq!(v.apply(Collected, Copy, &[1]).unwrap().added, 1);
    assert_eq!(fs::read_to_string(&ini).unwrap(), original);
    assert_eq!(v.apply(Collected, Move, &[1]).unwrap().removed, 1);
    assert_eq!(v.marks(Collected).len(), 1);
    assert_eq!(v.apply(Current, Delete, &[0]).unwrap().removed, 1);
    assert_eq!(v.apply(Collected, Move, &[0]).unwrap().added, 1);
    assert!(v.marks(Collected).is_empty());
    assert_eq!(v.marks(Current)[1].raw, A);
    v.apply(Current, Move, &[0, 1]).unwrap();
    assert!(v.marks(Current).is_empty());
    assert_eq!(v.marks(Collected).len(), 2);
    v.apply(Collected, Delete, &[1, 0]).unwrap();
    assert!(v.marks(Collected).is_empty());
}

#[test]
fn import_skips_duplicates_and_preserves_distinct_maps() {
    let dir = tempdir().unwrap();
    let ini = dir.path().join("game.ini");
    fs::write(&ini, A).unwrap();
    let other = dir.path().join("backup.noextension");
    let different = A.replace("False", "True");
    let second = A.replace("Dragontopia_WP", "Extinction_WP");
    fs::write(
        &other,
        format!("{different}\n{A}\n{second}\n{B}\nSavedMinimapMarks=broken\n"),
    )
    .unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(ini.clone()).unwrap();
    let r = v.import(&other).unwrap();
    assert_eq!((r.added, r.duplicates, r.invalid), (3, 1, 1));
    assert_eq!(v.import(&other).unwrap().added, 0);
    for tab in [Current, Collected] {
        let r = v.apply(tab, Move, &[0]).unwrap();
        assert_eq!((r.conflicts, r.removed), (1, 0));
    }
    assert_eq!(fs::read_to_string(&ini).unwrap(), A);
    let export = dir.path().join("archive.ini");
    v.export(Collected, &[0, 1, 2], &export).unwrap();
    assert!(v.export(Current, &[0], &export).is_err());
    assert_eq!(Document::read(&export).unwrap().marks.len(), 3);
    assert!(!fs::read_to_string(export).unwrap().contains("broken"));
}

#[test]
fn concurrent_game_write_or_backup_failure_cannot_lose_source() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.ini");
    let other = dir.path().join("other.bak");
    fs::write(&path, A).unwrap();
    fs::write(&other, B).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    v.import(&other).unwrap();
    fs::write(&path, format!("{A}\nExtra=1")).unwrap();
    assert!(v.apply(Collected, Move, &[0]).is_err());
    assert!(v.apply(Current, Delete, &[0]).is_err());
    v.reload().unwrap();
    fs::write(v.backups(), "blocked").unwrap();
    assert!(v.apply(Collected, Move, &[0]).is_err());
    assert!(v.apply(Current, Move, &[0]).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), format!("{A}\nExtra=1"));
    assert_eq!(v.marks(Collected)[0].raw, B);
}

#[test]
fn fresh_install_stays_unconfigured_until_a_valid_file_is_chosen() {
    let dir = tempdir().unwrap();
    let ini = dir.path().join("GameUserSettings.ini");
    fs::write(&ini, A).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    assert!(v.path.is_none() && v.doc.is_none() && v.load_error.is_none());
    assert!(v.marks(Current).is_empty());
    assert_eq!(v.import(&ini).unwrap().added, 1);
    assert!(v.choose(dir.path().join("missing.ini")).is_err());
    v.reload().unwrap();
    assert!(v.path.is_none() && v.doc.is_none() && v.load_error.is_none());
    assert!(v.apply(Collected, Copy, &[0]).is_err());
    assert!(v.apply(Collected, Move, &[0]).is_err());
    assert!(!v.backups().exists());
    assert_eq!(fs::read_to_string(&ini).unwrap(), A);
    drop(v);
    let mut v = Vault::open(dir.path().into()).unwrap();
    assert!(v.path.is_none() && v.load_error.is_none());
    assert_eq!(v.marks(Collected).len(), 1);
    v.choose(ini.clone()).unwrap();
    assert_eq!(v.path, Some(ini));
    assert_eq!(v.marks(Current).len(), 1);
}

#[test]
fn exported_waypoints_round_trip_without_accessing_a_real_game_installation() {
    let dir = tempdir().unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    let backup = dir.path().join("archive.txt");
    fs::write(&backup, format!("{A}\n{B}")).unwrap();
    v.import(&backup).unwrap();
    let file = dir.path().join("waypoints-only.ini");
    let indices = [0, 1];
    v.export(Collected, &indices, &file).unwrap();
    v.apply(Collected, Delete, &indices).unwrap();
    v.choose(file.clone()).unwrap();
    let original = fs::read(&file).unwrap();
    v.apply(Current, Move, &indices).unwrap();
    assert!(v.marks(Current).is_empty());
    v.apply(Collected, Copy, &indices).unwrap();
    assert_eq!(fs::read(file).unwrap(), original);
}

#[test]
fn waypoint_history_survives_restart_and_restores_all_maps_in_one_write() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("GameUserSettings.ini");
    let other_map = B.replace("Dragontopia", "TheIsland");
    let original = format!("{GAME_SECTION}\nPrivate=1\n{A}\n{other_map}\n{A}\n");
    fs::write(&path, &original).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    let first = v.backup_waypoints().unwrap();
    assert_eq!(first.count, 3);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    assert!(!fs::read_to_string(&first.path).unwrap().contains("Private"));
    let newer = A.replace("False", "True");
    let changed = format!(
        "\u{feff}{GAME_SECTION}\r\nPrivate=2\r\nSavedMinimapMarks=broken\r\n{newer}\r\n{B}\r\n[Other]\r\nX=1"
    );
    fs::write(&path, &changed).unwrap();
    assert!(v.backup_waypoints().is_err());
    assert!(v.restore(&first, Overwrite).is_err());
    v.reload().unwrap();
    let second = v.backup_waypoints().unwrap();
    drop(v);
    let mut v = Vault::open(dir.path().into()).unwrap();
    let history = backup::history(&v.backups()).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].path, second.path);
    assert_eq!(history[1].path, first.path);
    let r = v.restore(&history[1], Merge).unwrap();
    assert_eq!((r.added, r.duplicates, r.removed), (1, 2, 0));
    assert_eq!(fs::read_to_string(r.backup.unwrap()).unwrap(), changed);
    assert_eq!(v.marks(Current)[0].raw, newer);
    assert_eq!(v.marks(Current)[2].raw, other_map);
    assert!(v.restore(&first, Merge).unwrap().backup.is_none());
    let r = v.restore(&first, Overwrite).unwrap();
    assert_eq!((r.added, r.removed), (3, 3));
    let restored = changed.replace(
        &format!("{newer}\r\n{B}"),
        &format!("{A}\r\n{other_map}\r\n{A}"),
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), restored);
    assert!(v.restore(&first, Overwrite).unwrap().backup.is_none());
    let history = backup::history(&v.backups()).unwrap();
    assert_eq!(history.len(), 4);
    assert_eq!(history[1].kind, Kind::Automatic);
    v.restore(&history[1], Overwrite).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    assert!(v.marks(Collected).is_empty());
}

#[test]
fn damaged_snapshot_or_failed_automatic_backup_blocks_overwrite() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.ini");
    let mut v = Vault::open(dir.path().into()).unwrap();
    assert!(v.backup_waypoints().is_err() && v.backup_settings().is_err());
    assert!(backup::history(&v.backups()).unwrap().is_empty());
    fs::write(&path, format!("{A}\n{B}")).unwrap();
    v.choose(path.clone()).unwrap();
    let saved = v.backup_waypoints().unwrap();
    fs::write(&path, B).unwrap();
    v.reload().unwrap();
    fs::write(&saved.path, A).unwrap();
    assert!(v.restore(&saved, Overwrite).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), B);
    fs::write(&saved.path, format!("{A}\n{B}")).unwrap();
    v.root = dir.path().join("blocked");
    fs::write(&v.root, "blocked").unwrap();
    assert!(v.restore(&saved, Overwrite).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), B);
    assert_eq!(v.marks(Current).len(), 1);
}

#[test]
fn incomplete_writes_never_appear_in_backup_history() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("GameUserSettings.ini");
    fs::write(&path, A).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    let first = v.backup_waypoints().unwrap();
    let doc = v.doc.as_ref().unwrap();
    let result = backup::create(&v.backups(), Kind::Waypoints, 1, |out| {
        out.write_all(A.as_bytes())?;
        fs::write(&path, B)?;
        doc.unchanged(&path)
    });
    assert!(result.is_err());
    assert_eq!(fs::read_dir(v.backups()).unwrap().count(), 1);
    let history = backup::history(&v.backups()).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].path, first.path);
    assert_eq!(fs::read_to_string(&path).unwrap(), B);
}

#[test]
fn zip_history_contains_only_ini_files_from_the_selected_directory() {
    let dir = tempdir().unwrap();
    let game = dir.path().join("game");
    fs::create_dir_all(game.join("nested.ini")).unwrap();
    let path = game.join("GameUserSettings.ini");
    fs::write(&path, A).unwrap();
    let extra = [0xffu8, 0xfe, 0x41, 0];
    fs::write(game.join("Grafìca.INI"), extra).unwrap();
    fs::write(game.join("game.ini.bak"), B).unwrap();
    fs::write(game.join("nested.ini/skip.ini"), B).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    assert_eq!(v.game_folder(), Some(game.as_path()));
    let first = v.backup_settings().unwrap();
    fs::write(&path, B).unwrap();
    let second = v.backup_settings().unwrap();
    assert_ne!(first.path, second.path);
    let history = backup::history(&v.backups()).unwrap();
    assert_eq!(history.len(), 2);
    for (backup, expected) in history.iter().zip([B, A]) {
        assert_eq!(backup.kind, Kind::Settings);
        assert_eq!(backup.count, 2);
        let mut zip = zip::ZipArchive::new(fs::File::open(&backup.path).unwrap()).unwrap();
        assert_eq!(zip.len(), 2);
        for (name, data) in [
            ("GameUserSettings.ini", expected.as_bytes()),
            ("Grafìca.INI", &extra[..]),
        ] {
            let mut entry = zip.by_name(name).unwrap();
            assert_eq!(entry.compression(), zip::CompressionMethod::Deflated);
            let mut bytes = vec![];
            entry.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, data);
        }
    }
}
