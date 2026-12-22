use super::*;
use crate::{backup, ini::GAME_SECTION};
use std::fs;
use std::io::Read;
use tempfile::tempdir;

#[test]
fn graphics_only_game_file_needs_no_engine_or_waypoints() {
    let dir = tempdir().unwrap();
    let user = dir.path().join(GAME);
    let original = "[ScalabilityGroups]\nsg.TextureQuality=2";
    fs::write(&user, original).unwrap();
    let mut vault = Vault::open(dir.path().into()).unwrap();
    vault.choose(user.clone()).unwrap();
    vault
        .save_preset(&vault.graphics().unwrap(), "Textures")
        .unwrap();
    fs::write(&user, original.replace("=2", "=4")).unwrap();
    vault.reload().unwrap();
    vault
        .apply_preset(&vault.graphics().unwrap(), &vault.presets().unwrap()[0])
        .unwrap();
    assert_eq!(fs::read_to_string(user).unwrap(), original);
    assert!(!dir.path().join(ENGINE).exists());
    assert_eq!(backup::history(&vault.backups()).unwrap()[0].count, 1);
}

#[cfg(windows)]
#[test]
fn locked_engine_rolls_back_first_file_after_staging_and_backup() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempdir().unwrap();
    let game = dir.path().join(GAME);
    let engine = dir.path().join(ENGINE);
    let user_ini = format!("{GAME_SECTION}\nGamma1=2");
    let engine_ini = "[SystemSettings]\nr.Fog=1";
    fs::write(&game, &user_ini).unwrap();
    fs::write(&engine, engine_ini).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(game.clone()).unwrap();
    v.save_preset(&v.graphics().unwrap(), "Rain").unwrap();
    let changed = user_ini.replace("=2", "=3");
    fs::write(&game, &changed).unwrap();
    fs::write(&engine, engine_ini.replace("=1", "=0")).unwrap();
    v.reload().unwrap();
    // Allow reads and writes but prevent renaming the second file into place.
    let _lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(&engine)
        .unwrap();
    let preset = v.presets().unwrap().remove(0);
    assert!(v.apply_preset(&v.graphics().unwrap(), &preset).is_err());
    assert_eq!(backup::history(&v.backups()).unwrap()[0].count, 2);
    assert_eq!(fs::read_to_string(&game).unwrap(), changed);
    assert_eq!(
        fs::read_to_string(&engine).unwrap(),
        engine_ini.replace("=1", "=0")
    );
    v.doc.as_ref().unwrap().unchanged(&game).unwrap();
}

#[test]
fn presets_are_named_persistent_and_only_store_known_graphics() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(GAME);
    let game = format!(
        "{GAME_SECTION}\nGamma1=2.200000\nGamma2=invalid\nMusicAudioVolume=1\n\
        SavedMinimapMarks=broken\nbNew2027Setting=True\n[Startup]\nDLSSQualityMode=2\n\
        [ScalabilityGroups]\nsg.ShadowQuality=3\nsg.FutureQuality=1\n\
        [ServerSettings]\nGamma1=0\nServerPassword=private\n[Other]\nsg.ShadowQuality=3"
    );
    fs::write(&path, &game).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    let current = v.graphics().unwrap();
    assert!(!current.has_engine());
    assert_eq!(current.values.len(), 3);
    assert!(v.save_preset(&current, "  ").is_err());
    let id = v.save_preset(&current, "  Città  ").unwrap();
    assert!(v.save_preset(&current, "CITTÀ").is_err());
    v.save_preset(&current, "Other").unwrap();
    drop(v);

    let v = Vault::open(dir.path().into()).unwrap();
    let presets = v.presets().unwrap();
    assert_eq!(presets.len(), 2);
    assert_eq!(presets[1].id, id);
    assert_eq!(presets[1].name, "Città");
    assert_eq!(presets[1].values, current.values);
    assert!(v.rename_preset(&presets[1], "other").is_err());
    assert!(v.rename_preset(&presets[1], "").is_err());
    v.rename_preset(&presets[1], "Night").unwrap();
    assert!(v.delete_preset(&presets[1]).is_err());
    let presets = v.presets().unwrap();
    assert_eq!(presets[1].name, "Night");
    v.delete_preset(&presets[1]).unwrap();
    assert_eq!(v.presets().unwrap().len(), 1);
    let n: i64 = v
        .conn
        .query_row("SELECT count(*) FROM preset_values", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 3);
    assert_eq!(fs::read_to_string(path).unwrap(), game);
    assert!(!v.backups().exists());
}

#[test]
fn restore_keeps_unrelated_and_new_settings_in_both_files_and_backs_up_originals() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(GAME);
    let engine = dir.path().join(ENGINE);
    fs::write(&path, format!("{GAME_SECTION}\nResolutionSizeX=1920\n[Custom Cosmetics]\nResolutionSizeX=1600\n[ScalabilityGroups]\nsg.TextureQuality=2")).unwrap();
    fs::write(&engine, "[SystemSettings]\nr.VolumetricFog=0\nr.New=0\n[ConsoleVariables]\nr.VolumetricFog=1\n[/Script/Engine.RendererSettings]\nr.BloomQuality=3").unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    let current = v.graphics().unwrap();
    assert_eq!(current.values.len(), 6);
    let id = v.save_preset(&current, "Day").unwrap();
    // Simulate records from another version and a damaged value.
    v.conn
        .execute(
            "INSERT INTO preset_values VALUES(?, 'Engine.ini','[SystemSettings]','r.Future','0')",
            [id],
        )
        .unwrap();
    v.conn
        .execute(
            "INSERT INTO preset_values VALUES(?, 'Engine.ini','[SystemSettings]','r.Fog',?)",
            params![id, "1\nUnexpected=1"],
        )
        .unwrap();
    let preset = v.presets().unwrap().remove(0);
    assert_eq!(preset.values.len(), 6);
    let game_before = format!(
        "\u{feff}{GAME_SECTION}\r\nResolutionSizeX=1024\r\nSavedMinimapMarks=broken\r\n\
        Gamma1=5\r\n[Custom Cosmetics]\r\nResolutionSizeX=900\r\n[ScalabilityGroups]\r\nsg.SkyQuality=3\r\n[Other]\nResolutionSizeX=640"
    );
    let engine_before = "[systemsettings]\nr.volumetricfog = 1 # keep\nr.New=7\nr.Future=8\nr.Fog=0\n\
        [Core.System]\nPaths=foo\n[ConsoleVariables]\nr.VolumetricFog=0\n";
    fs::write(&path, &game_before).unwrap();
    fs::write(&engine, engine_before).unwrap();
    v.reload().unwrap();
    v.apply_preset(&v.graphics().unwrap(), &preset).unwrap();
    let expected = game_before
        .replace("=1024", "=1920")
        .replace("=900", "=1600")
        .replace("[Other]", "sg.TextureQuality=2\r\n[Other]");
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    let expected = engine_before
        .replace("= 1 #", "= 0 #")
        .replace("VolumetricFog=0", "VolumetricFog=1")
        + "[/Script/Engine.RendererSettings]\nr.BloomQuality=3\n";
    assert_eq!(fs::read_to_string(&engine).unwrap(), expected);
    v.apply_preset(&v.graphics().unwrap(), &preset).unwrap();
    let history = backup::history(&v.backups()).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].count, 2);
    let mut archive = zip::ZipArchive::new(fs::File::open(&history[0].path).unwrap()).unwrap();
    for (name, original) in [(GAME, game_before.as_str()), (ENGINE, engine_before)] {
        let mut bytes = vec![];
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(bytes, original.as_bytes());
    }
}

#[test]
fn stale_invalid_or_unwritable_input_never_leaves_a_partial_preset() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(GAME);
    let engine = dir.path().join(ENGINE);
    let original = format!("{GAME_SECTION}\nGamma1=2");
    let changed = format!("{GAME_SECTION}\nGamma1=5");
    let ini = "[SystemSettings]\nr.Fog=1";
    fs::write(&path, &original).unwrap();
    fs::write(&engine, ini).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    let current = v.graphics().unwrap();
    v.save_preset(&current, "Rain").unwrap();
    let preset = v.presets().unwrap().remove(0);
    fs::write(&path, &changed).unwrap();
    assert!(v.apply_preset(&current, &preset).is_err());
    v.reload().unwrap();
    let current = v.graphics().unwrap();
    fs::write(&engine, "[SystemSettings]\nr.Fog=unrecognized").unwrap();
    assert!(v.save_preset(&current, "stale").is_err());
    assert!(v.apply_preset(&current, &preset).is_err());
    assert!(v.apply_preset(&v.graphics().unwrap(), &preset).is_err());
    let new_engine = "[SystemSettings]\nr.Fog=0";
    fs::write(&engine, new_engine).unwrap();
    let current = v.graphics().unwrap();
    let original_permissions = fs::metadata(&engine).unwrap().permissions();
    let mut permissions = original_permissions.clone();
    permissions.set_readonly(true);
    fs::set_permissions(&engine, permissions).unwrap();
    let failed = v.apply_preset(&current, &preset);
    fs::set_permissions(&engine, original_permissions).unwrap();
    assert!(failed.is_err());
    assert!(!v.backups().exists());
    fs::write(v.backups(), "blocked").unwrap();
    assert!(v.apply_preset(&current, &preset).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    assert_eq!(fs::read_to_string(&engine).unwrap(), new_engine);
}

#[test]
fn engine_is_optional_and_only_created_for_saved_engine_values() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(GAME);
    let engine = dir.path().join(ENGINE);
    fs::write(&path, GAME_SECTION).unwrap();
    let mut v = Vault::open(dir.path().into()).unwrap();
    v.choose(path.clone()).unwrap();
    let current = v.graphics().unwrap();
    assert!(v.save_preset(&current, "empty").is_err());
    fs::write(&engine, "[ConsoleVariables]\nr.VolumetricCloud=1").unwrap();
    assert!(current.check_engine().is_err());
    v.save_preset(&v.graphics().unwrap(), "Clouds").unwrap();
    let preset = v.presets().unwrap().remove(0);
    fs::remove_file(&engine).unwrap();
    v.apply_preset(&v.graphics().unwrap(), &preset).unwrap();
    assert_eq!(
        fs::read_to_string(&engine).unwrap(),
        "[ConsoleVariables]\r\nr.VolumetricCloud=1\r\n"
    );
    assert_eq!(fs::read_to_string(path).unwrap(), GAME_SECTION);
}
