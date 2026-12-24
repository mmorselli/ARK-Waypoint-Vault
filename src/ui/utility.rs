use super::*;
use crate::backup::{self, Kind as BackupKind};
use std::path::Path;

#[derive(Default)]
pub(super) struct Utility {
    waypoints: Vec<Backup>,
    archives: Vec<Backup>,
    selected: usize,
    mode: RestoreMode,
}

impl App {
    pub(super) fn show_utility(&mut self) {
        let mut utility = Utility::default();
        match backup::history(&self.vault.backups()) {
            Ok(entries) => {
                (utility.archives, utility.waypoints) = entries
                    .into_iter()
                    .partition(|b| b.kind == BackupKind::Settings);
                if let Page::Utility(previous) = &self.page
                    && let Some(selected) = previous.waypoints.get(previous.selected)
                    && let Some(index) = utility
                        .waypoints
                        .iter()
                        .position(|b| b.path == selected.path)
                {
                    utility.selected = index;
                    utility.mode = previous.mode;
                }
            }
            Err(e) => self.error(e),
        }
        self.page = Page::Utility(utility);
    }

    pub(super) fn utility_view(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let left = rect(r.left(), r.top(), r.width() * 0.55, r.height() - 122.);
        let x = left.right() + 16.;
        let w = r.right() - x;
        let settings = rect(x, r.top(), w, r.height() - 268.);
        let collection = rect(x, r.bottom() - 252., w, 130.);
        let folders = rect(x, r.bottom() - 106., w, 106.);
        let calculator = rect(left.left(), folders.top(), left.width(), folders.height());
        for area in [left, settings, collection, folders] {
            paint(&p, area, 12, PANEL, LINE);
        }

        let current = self.vault.marks(Tab::Current).len();
        let ready = self.vault.doc.is_some() && !self.file_changed;
        let summary = if self.file_changed {
            "Press F5 to reload the game file".into()
        } else if !ready {
            "Choose a game file in Settings".into()
        } else {
            format!("{} across all maps", quantity(current, "current waypoint"))
        };
        heading(&p, left, "Waypoint backups", &summary);
        let save = button(
            ui,
            rect(left.right() - 202., left.top() + 20., 182., 39.),
            "save-waypoints",
            SAVE,
            "Back up waypoints",
            Kind::Primary.enabled(ready && current > 0),
        )
        .on_hover_text("Save all Current waypoints, including hidden points, to a new INI");

        heading(
            &p,
            settings,
            "Game settings",
            "All INI files in the game settings folder",
        );
        let game_folder = self.vault.game_folder();
        let zip = button(
            ui,
            rect(settings.right() - 145., settings.top() + 20., 125., 39.),
            "save-zip",
            SAVE,
            "Create ZIP",
            Kind::Normal.enabled(game_folder.is_some()),
        )
        .on_hover_text("Save a new ZIP in Backups. Subfolders are excluded.");

        let Page::Utility(utility) = &mut self.page else {
            return;
        };
        let mut history = left;
        history.max.y -= 153.;
        rows(ui, history, &utility.waypoints, Some(&mut utility.selected));
        rows(ui, settings, &utility.archives, None);
        let selected = utility.waypoints.get(utility.selected);

        let area = Rect::from_min_max(history.left_bottom(), left.max);
        let restore = restore_controls(ui, area, &mut utility.mode, selected, ready);
        let n = self.vault.marks(Tab::Collected).len();
        let (import, export) = collection_controls(ui, collection, n, selected.is_some());
        let folder = folder_controls(ui, folders, &self.vault);

        if barrier::launcher(ui, calculator).clicked() {
            match self.barrier.open(&mut self.vault) {
                Ok(()) => self.dialog = Some(Dialog::Barrier),
                Err(e) => self.error(e),
            }
        } else if save.clicked() {
            match self.vault.backup_waypoints() {
                Ok(backup) => {
                    utility.waypoints.insert(0, backup);
                    utility.selected = 0;
                    utility.mode = RestoreMode::Merge;
                    self.notify(format!(
                        "Saved {} to Backups",
                        quantity(current, "waypoint")
                    ));
                }
                Err(e) => self.error(e),
            }
        } else if zip.clicked() {
            match self.vault.backup_settings() {
                Ok(backup) => {
                    let count = backup.count;
                    utility.archives.insert(0, backup);
                    self.notify(format!(
                        "Saved {} to a new ZIP in Backups",
                        quantity(count, "INI file")
                    ));
                }
                Err(e) => self.error(e),
            }
        } else if restore.clicked()
            && let Some(backup) = selected
        {
            self.dialog = Some(Dialog::Restore(backup.clone(), utility.mode));
        } else if import.clicked()
            && let Some(backup) = selected
        {
            let path = backup.path.clone();
            self.import_file(&path);
        } else if export.clicked() {
            self.export_ids(Tab::Collected, (0..n).collect());
        } else if let Some(path) = folder
            && let Err(e) = open_dir(path)
        {
            self.error(e);
        }
    }
}

fn restore_controls(
    ui: &mut Ui,
    area: Rect,
    mode_choice: &mut RestoreMode,
    selected: Option<&Backup>,
    ready: bool,
) -> Response {
    let p = ui.painter().clone();
    let bottom = area.bottom();
    let start = area.left() + 20.;
    line(&p, area.left(), area.top(), area.right(), area.top(), LINE);
    txt(
        &p,
        pos2(start, bottom - 124.),
        "Restore to Current",
        strong(19.),
        TEXT,
    );
    if let Some(backup) = selected {
        p.text(
            pos2(area.right() - 20., bottom - 121.),
            Align2::RIGHT_CENTER,
            backup.local_time(),
            mono(14.),
            MINT,
        );
    }
    for (i, (mode, label)) in [
        (RestoreMode::Merge, "Merge"),
        (RestoreMode::Overwrite, "Overwrite"),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = if *mode_choice == mode {
            Kind::Selected
        } else {
            Kind::Normal
        };
        if button(
            ui,
            rect(start + 118. * i as f32, bottom - 60., 110., 39.),
            label,
            "",
            label,
            kind,
        )
        .clicked()
        {
            *mode_choice = mode;
        }
    }
    let (hint, color, kind) = match *mode_choice {
        RestoreMode::Merge => (
            "Keep current waypoints and add only missing ones.",
            MUTED,
            Kind::Primary,
        ),
        RestoreMode::Overwrite => (
            "Replace all current waypoints on every map with this backup.",
            AMBER,
            Kind::Danger,
        ),
    };
    txt(&p, pos2(start, bottom - 90.), hint, regular(15.), color);
    button(
        ui,
        rect(area.right() - 172., bottom - 60., 152., 39.),
        "restore-waypoints",
        RELOAD,
        "Restore…",
        kind.enabled(ready && selected.is_some()),
    )
}

fn collection_controls(
    ui: &mut Ui,
    collection: Rect,
    n: usize,
    has_backup: bool,
) -> (Response, Response) {
    let p = ui.painter().clone();
    let (x, w) = (collection.left(), collection.width());
    heading(
        &p,
        collection,
        "Collected",
        &format!(
            "{}  ·  Import the selected backup or export all",
            quantity(n, "waypoint")
        ),
    );
    let half = (w - 48.) / 2.;
    let import = button(
        ui,
        rect(x + 20., collection.top() + 74., half, 37.),
        "import-backup",
        IMPORT,
        "Import backup",
        Kind::Normal.enabled(has_backup),
    )
    .on_hover_text("Add the selected backup to Collected without changing Current");
    let export = button(
        ui,
        rect(x + 28. + half, collection.top() + 74., half, 37.),
        "export-collection",
        EXPORT,
        "Export collection",
        Kind::Normal.enabled(n > 0),
    );
    (import, export)
}

fn folder_controls<'a>(ui: &mut Ui, folders: Rect, vault: &'a Vault) -> Option<&'a Path> {
    let p = ui.painter().clone();
    let (x, w) = (folders.left(), folders.width());
    let game_folder = vault.game_folder();
    txt(
        &p,
        pos2(x + 20., folders.top() + 27.),
        "Folders",
        strong(20.),
        TEXT,
    );
    let data_width = (w - 48.) * 0.41;
    let data = button(
        ui,
        rect(x + 20., folders.top() + 49., data_width, 37.),
        "data-folder",
        FOLDER,
        "Open data folder",
        Kind::Normal,
    )
    .on_hover_text(vault.root.display().to_string());
    let game = button(
        ui,
        rect(
            x + 28. + data_width,
            folders.top() + 49.,
            w - 48. - data_width,
            37.,
        ),
        "game-folder",
        FOLDER,
        "Open game settings folder",
        Kind::Normal.enabled(game_folder.is_some()),
    )
    .on_hover_text(game_folder.map_or_else(
        || "Choose a game file in Settings".into(),
        |f| f.display().to_string(),
    ));
    if data.clicked() {
        Some(&vault.root)
    } else if game.clicked() {
        game_folder
    } else {
        None
    }
}

fn heading(p: &Painter, area: Rect, title: &str, description: &str) {
    let start = area.left_top() + vec2(20., 0.);
    txt(p, start + vec2(0., 27.), title, strong(21.), TEXT);
    clipped(
        p,
        Rect::from_min_size(start + vec2(0., 42.), vec2(area.width() - 40., 22.)),
        description,
        regular(14.),
        MUTED,
    );
}

fn rows(ui: &mut Ui, area: Rect, entries: &[Backup], mut selected: Option<&mut usize>) {
    let waypoints = selected.is_some();
    let p = ui.painter();
    let (x, y, right) = (area.left() + 20., area.top() + 88., area.right() - 23.);
    txt(p, pos2(x, y), "LOCAL TIME", strong(12.), MUTED);
    if waypoints {
        txt(
            p,
            pos2(x + area.width() * 0.49, y),
            "SOURCE",
            strong(12.),
            MUTED,
        );
    }
    p.text(
        pos2(right, y),
        Align2::RIGHT_CENTER,
        if waypoints { "WAYPOINTS" } else { "INI FILES" },
        strong(12.),
        MUTED,
    );
    line(p, x, y + 16., right, y + 16., LINE);
    let body = Rect::from_min_max(pos2(area.left() + 1., y + 17.), area.max - vec2(1., 9.));
    if entries.is_empty() {
        center(
            p,
            body.center(),
            if waypoints {
                "No waypoint backups yet"
            } else {
                "No ZIP archives yet"
            },
            regular(15.),
            MUTED,
        );
        return;
    }
    let mut list = ui.new_child(
        UiBuilder::new()
            .id_salt(("history", waypoints))
            .max_rect(body),
    );
    list.set_clip_rect(body);
    list.spacing_mut().item_spacing = Vec2::ZERO;
    ScrollArea::vertical()
        .id_salt(entries[0].created)
        .auto_shrink([false, false])
        .show_rows(&mut list, 40., entries.len(), |ui, range| {
            for i in range {
                let entry = &entries[i];
                let sense = if waypoints {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (r, response) = ui.allocate_exact_size(vec2(body.width(), 40.), sense);
                let y = r.center().y;
                let p = ui.painter();
                if let Some(index) = selected.as_deref_mut() {
                    if response.clicked() {
                        *index = i;
                    }
                    if *index == i {
                        p.rect_filled(r, 0, ACTIVE);
                        p.rect_filled(rect(r.left(), r.top(), 3., r.height()), 0, MINT);
                    } else if response.hovered() {
                        p.rect_filled(r, 0, FAINT);
                    }
                    let (name, color) = if entry.kind == BackupKind::Automatic {
                        ("Automatic", MUTED)
                    } else {
                        ("Manual", MINT)
                    };
                    txt(
                        p,
                        pos2(x + area.width() * 0.49, y - 2.),
                        name,
                        regular(14.),
                        color,
                    );
                }
                txt(p, pos2(x, y + 2.), &entry.local_time(), mono(14.), TEXT);
                p.text(
                    pos2(right, y + 2.),
                    Align2::RIGHT_CENTER,
                    entry.count.to_string(),
                    mono(15.),
                    TEXT,
                );
                line(p, x, r.bottom() - 1., right, r.bottom() - 1., LINE);
                response
                    .on_hover_cursor(if waypoints {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    })
                    .on_hover_text(entry.path.display().to_string());
            }
        });
}

fn open_dir(path: &Path) -> Result<()> {
    anyhow::ensure!(path.is_dir(), "Cannot find {}", path.display());
    std::process::Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(path)
    .spawn()?;
    Ok(())
}
