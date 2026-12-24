use super::*;
use std::fs;

fn frame(app: &mut App, ctx: &Context, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(rect(0., 0., 1024., 640.)),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.render(ctx));
}
fn click(app: &mut App, ctx: &Context, x: f32, y: f32) {
    let pos = pos2(x, y);
    frame(app, ctx, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    frame(app, ctx, vec![]);
}

fn accept(app: &mut App, ctx: &Context) {
    frame(app, ctx, vec![]);
    let popup = ctx.memory(|m| m.area_rect(Id::new("popup")).unwrap());
    click(app, ctx, popup.right() - 70., popup.bottom() - 40.);
}

#[test]
fn graphics_preset_dialogs_save_rename_preview_apply_and_delete() {
    use crate::ini::GAME_SECTION;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("GameUserSettings.ini");
    let engine = dir.path().join("Engine.ini");
    fs::write(&path, format!("{GAME_SECTION}\nGamma1=2")).unwrap();
    fs::write(&engine, "[SystemSettings]\nr.Fog=1").unwrap();
    let mut vault = Vault::open(dir.path().into()).unwrap();
    let ctx = Context::default();
    vault.choose(path.clone()).unwrap();
    let mut app = App::new(&ctx, vault);
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, 715., 40.);
    assert!(matches!(app.page, Page::Preset(_)));
    click(&mut app, &ctx, 305., 130.);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Preset(PresetAction::Save))
    ));
    assert!(app.vault.presets().unwrap().is_empty());
    frame(&mut app, &ctx, vec![Event::Text("High detail".into())]);
    accept(&mut app, &ctx);
    assert!(app.dialog.is_none());
    assert_eq!(app.vault.presets().unwrap()[0].name, "High detail");
    click(&mut app, &ctx, 305., 130.);
    frame(&mut app, &ctx, vec![Event::Text("high DETAIL".into())]);
    accept(&mut app, &ctx);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Preset(PresetAction::Save))
    ));
    click(&mut app, &ctx, 60., 170.);
    assert!(app.dialog.is_none());
    click(&mut app, &ctx, 110., 544.);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Preset(PresetAction::Rename))
    ));
    frame(&mut app, &ctx, vec![Event::Text("Foggy".into())]);
    accept(&mut app, &ctx);
    assert_eq!(app.vault.presets().unwrap()[0].name, "Foggy");
    click(&mut app, &ctx, 900., 546.);
    assert!(app.dialog.is_none(), "Matching preset requires no write");
    fs::write(&engine, "[SystemSettings]\nr.Fog=0\nr.New=5").unwrap();
    app.next_check = Instant::now();
    frame(&mut app, &ctx, vec![]);
    assert!(app.file_changed);
    fs::write(&path, format!("{GAME_SECTION}\nGamma1=4\nExtra=9")).unwrap();
    app.reload();
    click(&mut app, &ctx, 900., 130.);
    click(&mut app, &ctx, 900., 546.);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Preset(PresetAction::Apply))
    ));
    click(&mut app, &ctx, 60., 170.);
    assert!(!app.vault.backups().exists());
    click(&mut app, &ctx, 900., 546.);
    accept(&mut app, &ctx);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{GAME_SECTION}\nGamma1=2\nExtra=9")
    );
    assert_eq!(
        fs::read_to_string(&engine).unwrap(),
        "[SystemSettings]\nr.Fog=1\nr.New=5"
    );
    click(&mut app, &ctx, 295., 544.);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Preset(PresetAction::Delete))
    ));
    assert_eq!(app.vault.presets().unwrap().len(), 1);
    accept(&mut app, &ctx);
    assert!(app.vault.presets().unwrap().is_empty());
    click(&mut app, &ctx, 320., 40.);
    assert!(matches!(app.page, Page::Waypoints));
}

#[test]
fn first_launch_allows_collection_use_without_a_game_file() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path().into()).unwrap();
    let ctx = Context::default();
    let mut app = App::new(&ctx, vault);
    frame(&mut app, &ctx, vec![]);
    app.reload();
    frame(&mut app, &ctx, vec![]);
    assert!(app.regions.is_empty() && app.dialog.is_none() && !app.file_changed);
    assert!(app.vault.path.is_none());
    click(&mut app, &ctx, 650., 42.);
    assert!(matches!(app.page, Page::Utility(_)));
    click(&mut app, &ctx, 455., 136.);
    click(&mut app, &ctx, 915., 133.);
    click(&mut app, &ctx, 465., 421.);
    assert!(app.dialog.is_none() && !app.vault.backups().exists());

    let backup = dir.path().join("archive.txt");
    fs::write(
        &backup,
        r#"SavedMinimapMarks=(Name="Base",Location=(X=0,Y=0,Z=0),MapName="Custom_WP")"#,
    )
    .unwrap();
    app.vault.import(&backup).unwrap();
    click(&mut app, &ctx, 491., 45.);
    assert_eq!(app.tab, Tab::Collected);
    click(&mut app, &ctx, 305., 263.);
    assert_eq!(app.selected.len(), 1);
    click(&mut app, &ctx, 276., 558.);
    click(&mut app, &ctx, 450., 558.);
    assert!(app.dialog.is_none());
    assert_eq!(app.vault.marks(Tab::Collected).len(), 1);
    assert!(app.vault.path.is_none());
    click(&mut app, &ctx, 400., 621.);
    assert!(matches!(app.dialog, Some(Dialog::Settings)));
}

fn open_barrier(app: &mut App, ctx: &Context) -> Rect {
    frame(app, ctx, vec![]);
    click(app, ctx, 650., 42.);
    click(app, ctx, 205., 532.);
    assert!(matches!(app.dialog, Some(Dialog::Barrier)));
    frame(app, ctx, vec![]);
    ctx.memory(|m| m.area_rect(Id::new("popup")).unwrap())
}

#[test]
fn barrier_day_arrows_and_typed_values_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let start = || {
        let ctx = Context::default();
        let mut app = App::new(&ctx, Vault::open(dir.path().into()).unwrap());
        let popup = open_barrier(&mut app, &ctx);
        (app, ctx, popup)
    };
    let (mut app, ctx, popup) = start();
    assert_eq!(app.barrier.day, "10");
    click(&mut app, &ctx, popup.left() + 90., popup.top() + 110.);
    frame(&mut app, &ctx, vec![Event::Text("11".into())]);
    drop(app);

    let (mut app, ctx, popup) = start();
    assert_eq!(app.barrier.day, "11");
    assert!(app.barrier.status().unwrap().open);
    let x = popup.center().x - 22.;
    click(&mut app, &ctx, x, popup.top() + 102.);
    assert_eq!(app.barrier.day, "12");
    assert!(!app.barrier.status().unwrap().open);
    click(&mut app, &ctx, x, popup.top() + 119.);
    assert_eq!(app.barrier.day, "11");
    click(&mut app, &ctx, x, popup.top() + 102.);
    click(&mut app, &ctx, popup.left() + 90., popup.top() + 110.);
    frame(&mut app, &ctx, vec![Event::Text("-1".into())]);
    assert!(app.barrier.status().is_err());
    accept(&mut app, &ctx);
    drop(app);

    let (mut app, ctx, popup) = start();
    assert_eq!(app.barrier.day, "12");
    click(&mut app, &ctx, popup.left() + 90., popup.top() + 110.);
    frame(&mut app, &ctx, vec![Event::Text("0".into())]);
    click(&mut app, &ctx, x, popup.top() + 119.);
    assert_eq!(app.barrier.day, "0");
    assert_eq!(app.barrier.time, "12:00");
}

#[test]
fn barrier_updates_in_utility_without_a_game_file() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path().into()).unwrap();
    let ctx = Context::default();
    let mut app = App::new(&ctx, vault);
    let popup = open_barrier(&mut app, &ctx);
    click(&mut app, &ctx, popup.left() + 90., popup.top() + 110.);
    frame(&mut app, &ctx, vec![Event::Text("12".into())]);
    click(&mut app, &ctx, popup.right() - 90., popup.top() + 110.);
    frame(&mut app, &ctx, vec![Event::Text("06:00".into())]);
    let status = app.barrier.status().unwrap();
    assert!(!status.open);
    assert_eq!(status.real_minutes, 75.);

    click(&mut app, &ctx, popup.left() + 95., popup.top() + 154.);
    // Let the server section expand and the dialog recenter.
    for _ in 0..15 {
        frame(&mut app, &ctx, vec![]);
    }
    let expanded = ctx.memory(|m| m.area_rect(Id::new("popup")).unwrap());
    assert!(expanded.height() > popup.height(), "{popup:?} {expanded:?}");
    assert!(ctx.screen_rect().contains_rect(expanded));
    click(
        &mut app,
        &ctx,
        expanded.right() - 90.,
        expanded.top() + 282.,
    );
    frame(&mut app, &ctx, vec![Event::Text("30,5".into())]);
    assert_eq!(app.barrier.status().unwrap().real_minutes, 38.125);
    click(
        &mut app,
        &ctx,
        expanded.right() - 70.,
        expanded.top() + 322.,
    );
    assert_eq!(app.barrier.status().unwrap().real_minutes, 75.);
    accept(&mut app, &ctx);
    assert!(app.dialog.is_none() && matches!(app.page, Page::Utility(_)));
    assert!(app.vault.path.is_none() && !app.vault.backups().exists());
}

#[test]
fn utility_selects_a_previous_backup_and_confirms_before_restoring() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("GameUserSettings.ini");
    let mark = r#"SavedMinimapMarks=(Name="Base",Location=(X=0,Y=0,Z=0),MapName="Custom_WP")"#;
    let old = format!("{mark}\r\n{}\r\n", mark.replace("Custom", "Other"));
    let new = mark.replace("Base", "Cave");
    fs::write(&path, &old).unwrap();
    let mut vault = Vault::open(dir.path().into()).unwrap();
    vault.choose(path.clone()).unwrap();
    let ctx = Context::default();
    let mut app = App::new(&ctx, vault);
    app.query = "filter out all results".into();
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, 650., 42.);
    click(&mut app, &ctx, 455., 136.);
    click(&mut app, &ctx, 915., 133.);
    let history = crate::backup::history(&app.vault.backups()).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].kind, crate::backup::Kind::Settings);
    assert_eq!(history[1].count, 2);
    fs::write(&path, &new).unwrap();
    app.reload();
    click(&mut app, &ctx, 455., 136.);
    click(&mut app, &ctx, 162., 261.);
    app.reload();
    click(&mut app, &ctx, 465., 421.);
    assert!(
        matches!(&app.dialog, Some(Dialog::Restore(b, RestoreMode::Merge)) if b.path == history[1].path)
    );
    click(&mut app, &ctx, 80., 120.);
    assert!(app.dialog.is_none());
    click(&mut app, &ctx, 213., 421.);
    click(&mut app, &ctx, 465., 421.);
    assert!(
        matches!(&app.dialog, Some(Dialog::Restore(b, RestoreMode::Overwrite)) if b.path == history[1].path)
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), new);
    frame(&mut app, &ctx, vec![]);
    let popup = ctx.memory(|m| m.area_rect(Id::new("popup")).unwrap());
    click(&mut app, &ctx, popup.right() - 70., popup.bottom() - 40.);
    assert!(app.dialog.is_none() && matches!(app.page, Page::Waypoints));
    assert_eq!(app.tab, Tab::Current);
    assert_eq!(app.regions.len(), 2);
    assert_eq!(fs::read_to_string(&path).unwrap(), old);
    click(&mut app, &ctx, 650., 42.);
    click(&mut app, &ctx, 683., 420.);
    assert!(matches!(app.page, Page::Waypoints));
    assert_eq!(app.tab, Tab::Collected);
    assert_eq!(app.vault.marks(Tab::Collected)[0].raw, new);
    assert_eq!(fs::read_to_string(&path).unwrap(), old);
}

#[test]
fn desktop_clicks_tabs_selection_copy_and_move_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::open(dir.path().into()).unwrap();
    let path = dir.path().join("test.ini");
    let mark = r#"SavedMinimapMarks=(Name="Base",Location=(X=0,Y=0,Z=0),MapName="Custom_WP")"#;
    fs::write(
        &path,
        format!(
            "{mark}\n{}\n{}",
            mark.replace("Base", "Cave"),
            mark.replace("Custom", "Mod")
        ),
    )
    .unwrap();
    vault.choose(path.clone()).unwrap();
    let ctx = Context::default();
    let mut app = App::new(&ctx, vault);
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.map, 0);
    click(&mut app, &ctx, 305., 263.);
    assert_eq!(app.selected.len(), 1);
    click(&mut app, &ctx, 247., 309.);
    assert_eq!(app.selected.len(), 2);
    click(&mut app, &ctx, 276., 558.);
    assert_eq!(app.vault.marks(Tab::Collected).len(), 2);
    click(&mut app, &ctx, 491., 45.);
    assert_eq!(app.tab, Tab::Collected);
    assert!(app.selected.is_empty());
    click(&mut app, &ctx, 308., 266.);
    click(&mut app, &ctx, 450., 558.);
    assert!(matches!(app.dialog, Some(Dialog::Confirm(Action::Move, _))));
    click(&mut app, &ctx, 70., 124.);
    assert!(app.dialog.is_none());
    assert_eq!(app.vault.marks(Tab::Collected).len(), 2);
    click(&mut app, &ctx, 100., 525.);
    assert_eq!(app.vault.marks(Tab::Collected).len(), 3);
    click(&mut app, &ctx, 111., 259.);
    assert_eq!(app.map, 1);
    assert_eq!(app.regions[1].key, "Mod_WP");
    assert!(!app.vault.backups().exists());
    click(&mut app, &ctx, 799., 284.);
    assert_eq!(app.selected.len(), 1, "select a pin on the chart");
    fs::write(&path, mark).unwrap();
    app.next_check = Instant::now();
    frame(&mut app, &ctx, vec![]);
    assert!(app.file_changed);
    click(&mut app, &ctx, 400., 621.);
    assert!(!app.file_changed);
    assert_eq!(app.vault.marks(Tab::Current).len(), 1);
    assert_eq!(app.vault.marks(Tab::Collected).len(), 3);
}
