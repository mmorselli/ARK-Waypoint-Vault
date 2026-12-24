use super::*;
use rfd::FileDialog;
use std::path::Path;

impl App {
    pub(super) fn notify(&mut self, msg: String) {
        self.notice = Some((msg, Instant::now() + Duration::from_secs(5)));
    }
    pub(super) fn error(&mut self, e: anyhow::Error) {
        self.dialog = Some(Dialog::Message(
            "Could not complete the operation".into(),
            format!("{e:#}"),
        ));
    }
    pub(super) fn reload(&mut self) {
        self.file_changed = false;
        if let Err(e) = self.vault.reload() {
            self.error(e);
            return;
        }
        self.rebuild();
        match self.page {
            Page::Utility(_) => self.show_utility(),
            Page::Preset(_) => self.show_presets(),
            Page::Waypoints => (),
        }
        if let Some(reason) = &self.vault.load_error {
            self.dialog = Some(Dialog::Message(
                "Cannot read the game file".into(),
                reason.clone(),
            ));
        } else {
            self.notify("Reloaded game settings and waypoints".into());
        }
    }
    pub(super) fn choose(&mut self) {
        let Some(file) = FileDialog::new()
            .set_title("Choose the current GameUserSettings.ini")
            .pick_file()
        else {
            return;
        };
        match self.vault.choose(file) {
            Ok(()) => {
                self.file_changed = false;
                self.tab = Tab::Current;
                self.rebuild();
                if matches!(self.page, Page::Preset(_)) {
                    self.show_presets();
                } else {
                    self.page = Page::Waypoints;
                }
                self.notify("Game file connected".into());
            }
            Err(e) => self.error(e),
        }
    }
    pub(super) fn import(&mut self) {
        if let Some(file) = FileDialog::new()
            .set_title("Import waypoints into Collected from any INI or backup")
            .pick_file()
        {
            self.import_file(&file);
        }
    }
    pub(super) fn import_file(&mut self, file: &Path) {
        match self.vault.import(file) {
            Ok(r) => {
                self.page = Page::Waypoints;
                self.tab = Tab::Collected;
                self.rebuild();
                self.dialog = Some(Dialog::Message(
                    "Import complete".into(),
                    format!(
                        "{}\n\n{}\n\nCurrent waypoints are unchanged.",
                        file.display(),
                        r.summary()
                    ),
                ));
            }
            Err(e) => self.error(e),
        }
    }
    pub(super) fn export(&mut self) {
        let mut ids = self.visible();
        if !self.selected.is_empty() {
            ids.retain(|i| self.selected.contains(i));
        }
        self.export_ids(self.tab, ids);
    }

    pub(super) fn export_ids(&mut self, tab: Tab, ids: Vec<usize>) {
        if ids.is_empty() {
            self.notify("No visible waypoints to export".into());
            return;
        }
        let Some(file) = FileDialog::new()
            .set_file_name("ARK-Waypoints.ini")
            .set_title("Export waypoints to a new file")
            .save_file()
        else {
            return;
        };
        match self.vault.export(tab, &ids, &file) {
            Ok(()) => self.notify(format!("Exported {}", quantity(ids.len(), "waypoint"))),
            Err(e) => self.error(e),
        }
    }
    pub(super) fn perform(&mut self, tab: Tab, action: Action, ids: Vec<usize>) {
        let result = self.vault.apply(tab, action, &ids);
        match result {
            Ok(r) => {
                if action != Action::Copy || tab != self.tab {
                    self.rebuild();
                }
                self.report(r);
            }
            Err(e) => {
                let _ = self.vault.reload();
                self.file_changed = false;
                self.rebuild();
                self.error(e);
            }
        }
    }
    fn report(&mut self, r: Report) {
        if r.conflicts > 0 {
            self.dialog = Some(Dialog::Message(
                "Different versions found".into(),
                format!(
                    "{}\n\nA waypoint with the same map, name, position and character has different data at the destination. Both versions have been preserved.",
                    r.summary()
                ),
            ));
        } else {
            self.notify(r.summary());
        }
    }

    fn dialog_body(&mut self, ui: &mut Ui, dialog: &Dialog) -> Option<Choice> {
        let mut choice = None;
        match dialog {
            Dialog::Settings => {
                let path = self.vault.path.as_deref().map_or_else(
                    || "No game file selected".into(),
                    |p| p.display().to_string(),
                );
                field(ui, "CURRENT GAME FILE", &path);
                if let Some(reason) = &self.vault.load_error {
                    ui.colored_label(AMBER, reason);
                }
                if let Some(doc) = &self.vault.doc
                    && !doc.invalid.is_empty()
                {
                    ui.colored_label(
                        AMBER,
                        format!(
                            "Malformed waypoint lines preserved: {:?}",
                            &doc.invalid[..doc.invalid.len().min(20)]
                        ),
                    );
                }
                if secondary(ui, "Choose game file…") {
                    choice = Some(Choice::Choose);
                }
                ui.separator();
                ui.label(
                    RichText::new(concat!(
                        "Waypoint Vault  ",
                        env!("CARGO_PKG_VERSION"),
                        "   /   Unofficial ARK companion"
                    ))
                    .color(MUTED),
                );
                ui.horizontal(|ui| {
                    ui.hyperlink_to(
                        "Map images · ARK Wiki",
                        "https://ark.wiki.gg/wiki/Category:Map_images",
                    );
                    ui.hyperlink_to(
                        "Data maps",
                        "https://ark.wiki.gg/wiki/Data_maps#Explorer_Maps",
                    );
                    ui.hyperlink_to(
                        "CC BY-NC-SA 4.0",
                        "https://creativecommons.org/licenses/by-nc-sa/4.0/",
                    );
                });
            }
            Dialog::Barrier => {
                barrier::show(ui, &mut self.barrier);
                if let Some(day) = self.barrier.day_number()
                    && day != self.vault.barrier_day
                    && let Err(e) = self.vault.set_barrier_day(day)
                {
                    self.error(e);
                }
            }
            Dialog::Preset(action) => {
                if let Page::Preset(page) = &mut self.page
                    && page.dialog(ui, *action, &self.vault)
                {
                    choice = Some(Choice::Accept);
                }
            }
            Dialog::Restore(backup, mode) => {
                let saved = quantity(backup.count, "saved waypoint");
                let current = quantity(self.vault.marks(Tab::Current).len(), "current waypoint");
                match mode {
                    RestoreMode::Merge => {
                        ui.label(format!("Merge {saved} into Current across all maps? Existing points keep their current data."));
                    }
                    RestoreMode::Overwrite => {
                        ui.colored_label(
                            RED,
                            format!("Replace {current} across all maps with {saved}?"),
                        );
                    }
                }
                ui.label("Other game settings and Collected will stay unchanged.");
                ui.colored_label(
                    AMBER,
                    "Close ARK first. The complete INI will be backed up before any change.",
                );
                field(ui, "BACKUP", &backup.path.display().to_string());
                if let Some(path) = &self.vault.path {
                    field(ui, "GAME FILE", &path.display().to_string());
                }
            }
            Dialog::Confirm(a, ids) => {
                let src = if self.tab == Tab::Current {
                    "Current"
                } else {
                    "Collected"
                };
                let dest = if self.tab == Tab::Current {
                    "Collected"
                } else {
                    "Current"
                };
                let what = quantity(ids.len(), "waypoint");
                ui.label(match a{
                        Action::Delete=>format!("Delete {what} from {src}?"),
                        Action::Copy=>format!("Copy {what} from {src} to {dest}? Existing points will be skipped."),
                        Action::Move=>format!("Move {what} from {src} to {dest}? If an exact copy is already in {dest}, only the copy in {src} will be removed."),
                    });
                let preview = ids
                    .iter()
                    .take(6)
                    .map(|&i| self.vault.marks(self.tab)[i].label())
                    .collect::<Vec<_>>()
                    .join(", ");
                ui.add(Label::new(RichText::new(preview).strong()).truncate());
                if *a == Action::Delete && self.tab == Tab::Collected {
                    ui.colored_label(RED, "Deletion from the local database is permanent.");
                } else {
                    ui.colored_label(AMBER,"Close ARK before continuing. A full backup will be saved first if the file changes.");
                    if let Some(path) = &self.vault.path {
                        field(ui, "GAME FILE", &path.display().to_string());
                    }
                }
            }
            Dialog::Message(_, message) => {
                ui.label(message);
            }
            Dialog::Details(i) => {
                let m = &self.vault.marks(self.tab)[*i];
                field(ui, "NAME", m.label());
                field(
                    ui,
                    "MAP / TAG / ID",
                    &format!("{}   •   {}   •   {}", m.map, m.tag, m.id),
                );
                field(
                    ui,
                    "X / Y / Z",
                    &format!("{}   /   {}   /   {}", m.xyz[0], m.xyz[1], m.xyz[2]),
                );
                let flag = |v: bool| if v { "On" } else { "Off" };
                ui.label(format!(
                    "Icon   {}      Label   {}      Character   {}",
                    flag(m.showing),
                    flag(m.text),
                    m.character
                ));
                ui.separator();
                ui.add(
                    Label::new(RichText::new(&m.raw).monospace().color(MUTED))
                        .wrap()
                        .selectable(true),
                );
                if secondary(ui, "Copy INI line") {
                    ui.ctx().copy_text(m.raw.clone());
                    choice = Some(Choice::Copied);
                }
            }
        }
        choice
    }

    pub(super) fn modal(&mut self, ctx: &Context) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let frame = Frame::new()
            .fill(PANEL)
            .inner_margin(24)
            .corner_radius(14)
            .stroke(Stroke::new(1_f32, LINE));
        let modal = Modal::new(Id::new("popup"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(185));
        let result = modal.show(ctx, |ui| {
            ui.set_width(514.);
            ui.spacing_mut().item_spacing = vec2(8., 11.);
            let (title, accept, destructive) = match &dialog {
                Dialog::Settings => ("Settings", "Done", false),
                Dialog::Barrier => (barrier::TITLE, "Done", false),
                Dialog::Details(_) => ("Waypoint details", "Done", false),
                Dialog::Message(title, _) => (&**title, "OK", false),
                Dialog::Preset(action) => action.labels(),
                Dialog::Restore(_, RestoreMode::Merge) => ("Restore to Current", "Merge", false),
                Dialog::Restore(_, RestoreMode::Overwrite) => {
                    ("Restore to Current", "Overwrite", true)
                }
                Dialog::Confirm(a, _) => match a {
                    Action::Copy => ("Copy to Current", "Copy", false),
                    Action::Move => ("Move waypoints", "Move", false),
                    Action::Delete => ("Delete waypoints", "Delete", true),
                },
            };
            ui.heading(title);
            ui.add_space(2.);
            let mut choice = ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() - 190.).max(200.))
                .show(ui, |ui| self.dialog_body(ui, &dialog))
                .inner;
            ui.add_space(6.);
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
            if matches!(
                dialog,
                Dialog::Confirm(..) | Dialog::Restore(..) | Dialog::Preset(_)
            ) && button(
                ui,
                rect(area.right() - 225., area.top(), 102., 38.),
                "cancel",
                "",
                "Cancel",
                Kind::Normal,
            )
            .clicked()
            {
                choice = Some(Choice::Cancel);
            }
            let enabled = match (&dialog, &self.page) {
                (Dialog::Preset(action), Page::Preset(page)) => {
                    page.can_submit(*action, self.file_changed)
                }
                _ => true,
            };
            if button(
                ui,
                rect(area.right() - 112., area.top(), 112., 38.),
                "accept",
                "",
                accept,
                if !enabled {
                    Kind::Disabled
                } else if destructive {
                    Kind::Danger
                } else {
                    Kind::Primary
                },
            )
            .clicked()
            {
                choice = Some(Choice::Accept);
            }
            choice.filter(|c| enabled || !matches!(c, Choice::Accept))
        });
        if result.should_close() {
            self.dialog = None;
            return;
        }
        if let Some(choice) = result.inner {
            self.dialog = None;
            match choice {
                Choice::Accept => match dialog {
                    Dialog::Confirm(action, ids) => self.perform(self.tab, action, ids),
                    Dialog::Preset(action) => self.perform_preset(action),
                    Dialog::Restore(backup, mode) => match self.vault.restore(&backup, mode) {
                        Ok(report) => {
                            self.page = Page::Waypoints;
                            self.tab = Tab::Current;
                            self.file_changed = false;
                            self.rebuild();
                            self.report(report);
                        }
                        Err(e) => self.error(e),
                    },
                    _ => (),
                },
                Choice::Cancel => (),
                Choice::Choose => self.choose(),
                Choice::Copied => self.notify("INI line copied".to_owned()),
            }
        }
    }
}
enum Choice {
    Accept,
    Cancel,
    Choose,
    Copied,
}

fn field(ui: &mut Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).size(12.).color(MINT).strong());
    ui.add(
        Label::new(RichText::new(value).monospace())
            .selectable(true)
            .wrap(),
    );
}
fn secondary(ui: &mut Ui, title: &str) -> bool {
    ui.add(Button::new(title).min_size(vec2(0., 32.)).corner_radius(6))
        .clicked()
}
