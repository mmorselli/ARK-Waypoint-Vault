use super::*;
use crate::{
    ini::graphics::{ENGINE, GAME, Values},
    vault::presets::{Graphics, Preset},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum PresetAction {
    Save,
    Rename,
    Delete,
    Apply,
}

impl PresetAction {
    pub(super) fn labels(self) -> (&'static str, &'static str, bool) {
        match self {
            Self::Save => ("Save current graphics", "Save", false),
            Self::Rename => ("Rename preset", "Rename", false),
            Self::Delete => ("Delete preset", "Delete", true),
            Self::Apply => ("Apply graphics preset", "Apply", false),
        }
    }
}

#[derive(Default)]
pub(super) struct PresetPage {
    presets: Vec<Preset>,
    selected: usize,
    current: Option<Graphics>,
    problem: Option<String>,
    changes_only: bool,
    name: String,
    focus_name: bool,
}

impl App {
    pub(super) fn show_presets(&mut self) {
        let previous = match &self.page {
            Page::Preset(page) => page.selected().map(|p| p.id),
            _ => None,
        };
        self.load_presets(previous);
    }

    fn load_presets(&mut self, select: Option<i64>) {
        let mut page = PresetPage::default();
        match self.vault.presets() {
            Ok(presets) => {
                page.selected = presets
                    .iter()
                    .position(|p| Some(p.id) == select)
                    .unwrap_or(0);
                page.presets = presets;
            }
            Err(e) => self.error(e),
        }
        if self.vault.doc.is_some() {
            match self.vault.graphics() {
                Ok(current) => page.current = Some(current),
                Err(e) => page.problem = Some(format!("{e:#}")),
            }
        }
        self.page = Page::Preset(Box::new(page));
        self.next_check = Instant::now();
    }

    pub(super) fn preset_view(&mut self, ui: &mut Ui, r: Rect) {
        let Page::Preset(page) = &mut self.page else {
            return;
        };
        let left = rect(
            r.left(),
            r.top(),
            (r.width() * 0.34).clamp(365., 434.),
            r.height(),
        );
        let right = Rect::from_min_max(left.right_top() + vec2(16., 0.), r.max);
        let mut action = page.library(ui, left, self.file_changed);
        page.preview(ui, right);
        let p = ui.painter().clone();
        let bottom = right.bottom();
        line(
            &p,
            right.left(),
            bottom - 78.,
            right.right(),
            bottom - 78.,
            LINE,
        );
        let (hint, color) = if self.file_changed {
            ("Press F5 to refresh the preview.", AMBER)
        } else if let Some(error) = &page.problem {
            (error.as_str(), AMBER)
        } else if page.current.is_none() {
            ("Connect GameUserSettings.ini to compare settings.", MUTED)
        } else if page.selected().is_none() {
            ("Save the current graphics to create a preset.", MUTED)
        } else if page.differences().0 == 0 {
            ("No changes to apply.", MINT)
        } else {
            (
                "Only the settings listed in this preset will change.",
                MUTED,
            )
        };
        let hint_rect = rect(right.left() + 20., bottom - 60., right.width() - 213., 42.);
        clipped(&p, hint_rect, hint, regular(14.), color);
        ui.interact(hint_rect, ui.id().with("preset-status"), Sense::hover())
            .on_hover_text(hint);
        let area = rect(right.right() - 174., bottom - 59., 154., 40.);
        if self.vault.doc.is_none() {
            if button(
                ui,
                area,
                "preset-connect",
                FOLDER,
                "Choose file",
                Kind::Primary,
            )
            .clicked()
            {
                self.choose();
                return;
            }
        } else if button(
            ui,
            area,
            "apply-preset",
            RELOAD,
            "Apply preset…",
            Kind::Primary.enabled(!self.file_changed && page.differences().0 > 0),
        )
        .clicked()
        {
            action = Some(PresetAction::Apply);
        }
        if let Some(action) = action {
            page.name = if action == PresetAction::Rename {
                page.selected().unwrap().name.clone()
            } else {
                String::new()
            };
            page.focus_name = true;
            self.dialog = Some(Dialog::Preset(action));
        }
    }

    pub(super) fn perform_preset(&mut self, action: PresetAction) {
        let Page::Preset(page) = &self.page else {
            return;
        };
        let result = match action {
            PresetAction::Save => self
                .vault
                .save_preset(page.current.as_ref().unwrap(), &page.name)
                .map(|id| (Some(id), "Graphics preset saved")),
            PresetAction::Rename => {
                let preset = page.selected().unwrap();
                self.vault
                    .rename_preset(preset, &page.name)
                    .map(|()| (Some(preset.id), "Preset renamed"))
            }
            PresetAction::Delete => self
                .vault
                .delete_preset(page.selected().unwrap())
                .map(|()| (None, "Preset deleted")),
            PresetAction::Apply => {
                let preset = page.selected().unwrap();
                self.vault
                    .apply_preset(page.current.as_ref().unwrap(), preset)
                    .map(|()| (Some(preset.id), "Graphics preset applied"))
            }
        };
        match result {
            Ok((select, message)) => {
                self.load_presets(select);
                self.notify(message.into());
            }
            Err(e) => {
                self.next_check = Instant::now();
                self.error(e);
            }
        }
    }
}

impl PresetPage {
    fn selected(&self) -> Option<&Preset> {
        self.presets.get(self.selected)
    }

    pub(super) fn engine_changed(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|c| c.check_engine().is_err())
    }

    // Total changed values and the subset that need to be added.
    fn differences(&self) -> (usize, usize) {
        let (Some(preset), Some(current)) = (self.selected(), &self.current) else {
            return (0, 0);
        };
        let mut changed = 0;
        let mut missing = 0;
        for (k, v) in &preset.values {
            let value = current.values.get(k);
            changed += usize::from(value != Some(v));
            missing += usize::from(value.is_none());
        }
        (changed, missing)
    }

    fn duplicate(&self, action: PresetAction) -> bool {
        let name = self.name.trim().to_lowercase();
        self.presets.iter().enumerate().any(|(i, p)| {
            (action != PresetAction::Rename || i != self.selected) && p.name.to_lowercase() == name
        })
    }

    pub(super) fn can_submit(&self, action: PresetAction, stale: bool) -> bool {
        match action {
            PresetAction::Save | PresetAction::Rename => {
                !self.name.trim().is_empty()
                    && !self.duplicate(action)
                    && (action == PresetAction::Rename || !stale)
            }
            PresetAction::Apply => !stale && self.differences().0 > 0,
            PresetAction::Delete => true,
        }
    }

    pub(super) fn dialog(&mut self, ui: &mut Ui, action: PresetAction, vault: &Vault) -> bool {
        match action {
            PresetAction::Save | PresetAction::Rename => {
                if action == PresetAction::Save {
                    let current = self.current.as_ref().unwrap();
                    ui.label(format!(
                        "Save {} locally. The game files will stay unchanged.",
                        quantity(current.values.len(), "graphics setting")
                    ));
                    ui.colored_label(MUTED, sources(current));
                }
                ui.label("Preset name");
                let mut edit = TextEdit::singleline(&mut self.name)
                    .hint_text("e.g. High detail")
                    .desired_width(f32::INFINITY)
                    .show(ui);
                if self.focus_name {
                    edit.response.request_focus();
                    let range = text::CCursorRange::two(
                        text::CCursor::new(0),
                        text::CCursor::new(self.name.chars().count()),
                    );
                    edit.state.cursor.set_char_range(Some(range));
                    edit.state.store(ui.ctx(), edit.response.id);
                    self.focus_name = false;
                }
                if self.duplicate(action) {
                    ui.colored_label(AMBER, "A preset with this name already exists.");
                }
                return edit.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            PresetAction::Delete => {
                ui.label(format!(
                    "Permanently delete “{}” from local storage?",
                    self.selected().unwrap().name
                ));
                ui.colored_label(MUTED, "The game files will stay unchanged.");
            }
            PresetAction::Apply => {
                let current = self.current.as_ref().unwrap();
                let preset = self.selected().unwrap();
                let (changed, missing) = self.differences();
                ui.label(format!(
                    "Apply “{}” to the game settings in this folder?",
                    preset.name
                ));
                ui.monospace(vault.game_folder().unwrap().display().to_string());
                for file in [GAME, ENGINE] {
                    let n = preset
                        .values
                        .iter()
                        .filter(|(k, v)| k.file == file && current.values.get(*k) != Some(*v))
                        .count();
                    if n > 0 {
                        let label = match file {
                            ENGINE if !current.has_engine() => "Create Engine.ini",
                            GAME => vault
                                .path
                                .as_deref()
                                .and_then(|p| p.file_name()?.to_str())
                                .unwrap_or(GAME),
                            _ => file,
                        };
                        ui.colored_label(
                            MINT,
                            format!("{label}    •    {}", quantity(n, "change")),
                        );
                    }
                }
                if missing > 0 {
                    ui.label(format!(
                        "Missing settings to add    ·    {missing} of {changed}"
                    ));
                }
                ui.label("Waypoints and settings outside this preset will stay unchanged.");
                ui.colored_label(AMBER, "Close ARK first. A ZIP backup of existing files that change will appear in Utility.");
            }
        }
        false
    }

    fn library(&mut self, ui: &mut Ui, r: Rect, stale: bool) -> Option<PresetAction> {
        let p = ui.painter().clone();
        paint(&p, r, 12, PANEL, LINE);
        let (x, y, w) = (r.left() + 20., r.top(), r.width() - 40.);
        txt(&p, pos2(x, y + 32.), "Graphics presets", strong(21.), TEXT);
        let ready = !stale && self.current.as_ref().is_some_and(|c| !c.values.is_empty());
        let save = button(
            ui,
            rect(r.right() - 164., y + 15., 144., 38.),
            "save-preset",
            SAVE,
            "Save current…",
            Kind::Primary.enabled(ready),
        )
        .on_hover_text("Save the current graphics settings from disk as a new preset");
        let summary = self
            .current
            .as_ref()
            .map(sources)
            .unwrap_or_else(|| "Current settings unavailable".into());
        clipped(&p, rect(x, y + 60., w, 24.), &summary, regular(14.), MUTED);
        line(&p, x, y + 96., x + w, y + 96., LINE);
        let body = rect(r.left() + 1., y + 97., r.width() - 2., r.height() - 176.);
        if self.presets.is_empty() {
            let c = body.center();
            glyph(&p, c - vec2(0., 37.), SAVE, 29., MINT);
            center(&p, c + vec2(0., 10.), "No saved presets", strong(18.), TEXT);
            center(
                &p,
                c + vec2(0., 39.),
                "Your presets will appear here.",
                regular(14.),
                MUTED,
            );
        } else {
            let mut list = ui.new_child(UiBuilder::new().id_salt("presets").max_rect(body));
            list.set_clip_rect(body);
            list.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical()
                .id_salt(self.presets[0].id)
                .auto_shrink([false, false])
                .show_rows(&mut list, 68., self.presets.len(), |ui, range| {
                    for i in range {
                        let preset = &self.presets[i];
                        let (row, response) =
                            ui.allocate_exact_size(vec2(body.width(), 68.), Sense::click());
                        let p = ui.painter();
                        if response.clicked() {
                            self.selected = i;
                            self.changes_only = false;
                        }
                        if i == self.selected {
                            p.rect_filled(row, 0, ACTIVE);
                            p.rect_filled(rect(row.left(), row.top(), 3., row.height()), 0, MINT);
                        } else if response.hovered() {
                            p.rect_filled(row, 0, FAINT);
                        }
                        clipped(
                            p,
                            rect(x, row.top() + 8., w, 26.),
                            &preset.name,
                            strong(17.),
                            TEXT,
                        );
                        txt(p, pos2(x, row.top() + 47.), &preset.saved, mono(13.), MUTED);
                        p.text(
                            pos2(x + w, row.top() + 46.),
                            Align2::RIGHT_CENTER,
                            quantity(preset.values.len(), "setting"),
                            regular(13.),
                            MUTED,
                        );
                        line(p, x, row.bottom() - 1., x + w, row.bottom() - 1., LINE);
                        response
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(&preset.name);
                    }
                });
        }
        line(
            &p,
            r.left(),
            r.bottom() - 78.,
            r.right(),
            r.bottom() - 78.,
            LINE,
        );
        let half = (w - 10.) / 2.;
        let buttons = r.bottom() - 59.;
        let selected = self.selected().is_some();
        let rename = button(
            ui,
            rect(x, buttons, half, 40.),
            "rename-preset",
            "\u{E8AC}",
            "Rename…",
            Kind::Normal.enabled(selected),
        );
        let delete = button(
            ui,
            rect(x + half + 10., buttons, half, 40.),
            "delete-preset",
            DELETE,
            "Delete…",
            Kind::Danger.enabled(selected),
        );
        if save.clicked() {
            Some(PresetAction::Save)
        } else if rename.clicked() {
            Some(PresetAction::Rename)
        } else if delete.clicked() {
            Some(PresetAction::Delete)
        } else {
            None
        }
    }

    fn preview(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        paint(&p, r, 12, PANEL, LINE);
        let (x, y, w) = (r.left() + 20., r.top(), r.width() - 40.);
        let (changed, _) = self.differences();
        let comparing = self.selected().is_some() && self.current.is_some();
        if comparing
            && button(
                ui,
                rect(r.right() - 162., y + 17., 142., 36.),
                "changes-only",
                if self.changes_only { CHECK } else { "" },
                "Changes only",
                if self.changes_only {
                    Kind::Selected
                } else {
                    Kind::Normal
                },
            )
            .clicked()
        {
            self.changes_only = !self.changes_only;
        }
        let preset = self.selected();
        let title = preset.map_or("Current graphics", |p| p.name.as_str());
        clipped(
            &p,
            rect(x, y + 14., w - 158., 32.),
            title,
            strong(22.),
            TEXT,
        );
        let summary = if comparing {
            format!(
                "{}   ·   {}",
                quantity(preset.unwrap().values.len(), "saved setting"),
                quantity(changed, "change")
            )
        } else if preset.is_some() {
            "Saved values".into()
        } else {
            "Supported settings in your game files".into()
        };
        txt(&p, pos2(x, y + 59.), &summary, regular(14.), MUTED);
        let current = self.current.as_ref().map(|g| &g.values);
        let empty = Values::new();
        let values = preset.map(|p| &p.values).or(current).unwrap_or(&empty);
        let columns = [x, x + w * 0.56, x + w * 0.78, x + w];
        for (i, label) in ["SETTING", "CURRENT", "PRESET"].into_iter().enumerate() {
            txt(&p, pos2(columns[i], y + 92.), label, strong(12.), MUTED);
        }
        line(&p, x, y + 108., x + w, y + 108., LINE);
        let body = rect(r.left() + 1., y + 109., r.width() - 2., r.height() - 188.);
        if values.is_empty() || (self.changes_only && changed == 0) {
            let message = if self.current.is_none() && preset.is_none() {
                "No game settings available"
            } else if values.is_empty() {
                "No supported graphics settings found"
            } else {
                "All saved values match"
            };
            center(&p, body.center(), message, regular(16.), MUTED);
            return;
        }

        let mut table = ui.new_child(UiBuilder::new().id_salt("graphics-preview").max_rect(body));
        table.set_clip_rect(body);
        table.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt((preset.map(|p| p.id), self.changes_only))
            .auto_shrink([false, false])
            .show(&mut table, |ui| {
                for file in [GAME, ENGINE] {
                    let mut section = "";
                    for (key, value) in values.iter().filter(|(k, _)| k.file == file) {
                        let existing = current.and_then(|c| c.get(key));
                        let different = comparing && existing != Some(value);
                        if self.changes_only && !different {
                            continue;
                        }
                        if section != key.section {
                            section = key.section;
                            let (row, _) =
                                ui.allocate_exact_size(vec2(body.width(), 36.), Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(row, 0, TOP);
                            clipped(
                                p,
                                rect(x, row.top(), w, 36.),
                                &format!("{file}    {section}"),
                                mono(13.),
                                MINT,
                            );
                        }
                        let (row, response) =
                            ui.allocate_exact_size(vec2(body.width(), 33.), Sense::hover());
                        if !ui.is_rect_visible(row) {
                            continue;
                        }
                        let p = ui.painter();
                        if response.hovered() {
                            p.rect_filled(row, 0, FAINT);
                        }
                        let old = existing
                            .map_or(if comparing { "Missing" } else { "—" }, String::as_str);
                        let saved = preset.map_or("—", |_| value.as_str());
                        for (i, (text, color)) in [
                            (key.key, TEXT),
                            (old, MUTED),
                            (saved, if different { MINT } else { MUTED }),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            clipped(
                                p,
                                rect(columns[i], row.top(), columns[i + 1] - columns[i] - 8., 33.),
                                text,
                                mono(14.),
                                color,
                            );
                        }
                        line(p, x, row.bottom() - 1., x + w, row.bottom() - 1., LINE);
                        response.on_hover_text(format!(
                            "{}\nCurrent    {old}\nPreset      {saved}",
                            key.key
                        ));
                    }
                }
            });
    }
}

fn sources(graphics: &Graphics) -> String {
    let n = graphics.values.keys().filter(|k| k.file == GAME).count();
    let engine = if graphics.has_engine() {
        (graphics.values.len() - n).to_string()
    } else {
        "missing".into()
    };
    format!("{GAME}  ·  {n}       {ENGINE}  ·  {engine}")
}
