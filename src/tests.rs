use super::{
    ini::{Document, GAME_SECTION},
    vault::{Action::*, Tab::*, Vault},
};
use std::fs;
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
