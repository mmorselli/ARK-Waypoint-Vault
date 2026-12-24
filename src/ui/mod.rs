mod barrier;
mod chart;
mod dialogs;
mod list;
mod preset;
mod style;
#[cfg(test)]
mod tests;
mod utility;

use crate::{
    backup::Backup,
    maps::Region,
    vault::{Action, Report, RestoreMode, Tab, Vault},
};
use anyhow::Result;
use chart::Chart;
use eframe::egui::*;
use preset::{PresetAction, PresetPage};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use style::*;
use utility::Utility;

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Shown,
    Hidden,
}
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Latitude,
    Longitude,
    Original,
}

#[derive(Clone)]
enum Dialog {
    Settings,
    Barrier,
    Details(usize),
    Confirm(Action, Vec<usize>),
    Restore(Backup, RestoreMode),
    Preset(PresetAction),
    Message(String, String),
}

enum Page {
    Waypoints,
    Utility(Utility),
    Preset(Box<PresetPage>),
}

pub struct App {
    vault: Vault,
    tab: Tab,
    page: Page,
    barrier: barrier::Calculator,
    regions: Vec<Region>,
    map: usize,
    chart: Chart,
    query: String,
    filter: Filter,
    sort: Sort,
    selected: HashSet<usize>,
    focus: Option<usize>,
    scroll_to: Option<usize>,
    dialog: Option<Dialog>,
    notice: Option<(String, Instant)>,
    file_changed: bool,
    next_check: Instant,
    emblem: TextureHandle,
}

pub fn icon() -> IconData {
    IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 64,
        height: 64,
    }
}

fn quantity(n: usize, item: &str) -> String {
    format!("{n} {item}{}", if n == 1 { "" } else { "s" })
}

impl App {
    pub fn new(ctx: &Context, vault: Vault) -> Self {
        setup(ctx);
        let emblem = ctx.load_texture(
            "vault",
            ColorImage::from_rgba_unmultiplied([64, 64], &icon().rgba),
            TextureOptions::LINEAR,
        );
        let mut app = Self {
            vault,
            tab: Tab::Current,
            page: Page::Waypoints,
            barrier: Default::default(),
            regions: vec![],
            map: 0,
            chart: Chart::default(),
            query: String::new(),
            filter: Filter::All,
            sort: Sort::Name,
            selected: HashSet::new(),
            focus: None,
            scroll_to: None,
            dialog: None,
            notice: None,
            file_changed: false,
            next_check: Instant::now(),
            emblem,
        };
        app.rebuild();
        app
    }
    fn rebuild(&mut self) {
        let previous = self.regions.get(self.map).map(|r| r.name.clone());
        self.regions = Region::groups(self.vault.marks(self.tab));
        let index = self
            .regions
            .iter()
            .position(|r| Some(&r.name) == previous.as_ref())
            .or_else(|| {
                self.regions
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, r)| r.indices.len())
                    .map(|(i, _)| i)
            })
            .unwrap_or(0);
        self.change_map(index);
        if self.regions.is_empty() {
            self.chart.expanded = false;
        }
    }
    fn change_map(&mut self, index: usize) {
        self.map = index;
        self.chart.reset();
        self.query.clear();
        self.filter = Filter::All;
        self.selected.clear();
        self.focus = None;
        self.scroll_to = None;
    }
    fn visible(&self) -> Vec<usize> {
        let Some(region) = self.regions.get(self.map) else {
            return vec![];
        };
        let marks = self.vault.marks(self.tab);
        let q = self.query.to_lowercase();
        let mut shown: Vec<_> = region
            .indices
            .iter()
            .copied()
            .filter(|&i| {
                let m = &marks[i];
                (self.filter == Filter::All || (self.filter == Filter::Shown) == m.showing)
                    && (q.is_empty()
                        || m.name.to_lowercase().contains(&q)
                        || m.tag.to_lowercase().contains(&q)
                        || m.id.contains(&q))
            })
            .collect();
        match self.sort {
            Sort::Name => shown.sort_by_cached_key(|&i| marks[i].name.to_lowercase()),
            Sort::Latitude | Sort::Longitude => {
                let k = usize::from((self.sort == Sort::Latitude) == region.artwork.is_some());
                shown.sort_by(|&a, &b| marks[a].xyz[k].total_cmp(&marks[b].xyz[k]));
            }
            Sort::Original => (),
        }
        shown
    }
    fn select(&mut self, ctx: &Context, i: usize, visible: &[usize], multi: bool) {
        let mods = ctx.input(|s| s.modifiers);
        if mods.shift
            && let Some(from) = self
                .focus
                .and_then(|f| visible.iter().position(|&i| i == f))
            && let Some(to) = visible.iter().position(|&j| j == i)
        {
            if !mods.command {
                self.selected.clear();
            }
            self.selected
                .extend(visible[from.min(to)..=from.max(to)].iter().copied());
        } else if multi || mods.command {
            if !self.selected.insert(i) {
                self.selected.remove(&i);
            }
        } else {
            self.selected.clear();
            self.selected.insert(i);
        }
        self.focus = Some(i);
    }

    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let y = r.center().y;
        p.rect_filled(r, 0, TOP);
        line(&p, r.left(), r.bottom(), r.right(), r.bottom(), LINE);
        p.image(
            self.emblem.id(),
            box_at(pos2(43., y), 44., 44.),
            rect(0., 0., 1., 1.),
            TEXT,
        );
        txt(&p, pos2(76., y - 10.), "Waypoint Vault", strong(22.), TEXT);
        txt(
            &p,
            pos2(77., y + 14.),
            "ARK  /  SURVIVAL ASCENDED",
            mono(11.5),
            MUTED,
        );
        let mut x = (r.width() * 0.22).clamp(258., 338.);
        let mut tab_button =
            |label: &str, icon: &str, active: bool, width: f32, count: Option<usize>| {
                let b = rect(x, r.top(), width, r.height());
                let res = hit(ui, b, label);
                let c = if active {
                    MINT
                } else if res.hovered() {
                    TEXT
                } else {
                    MUTED
                };
                glyph(&p, pos2(x + 20., y), icon, 17., c);
                txt(&p, pos2(x + 37., y - 1.), label, strong(17.), c);
                if let Some(count) = count {
                    let at = pos2(b.right() - 29., y);
                    p.rect_filled(
                        box_at(at, if count > 99 { 39. } else { 30. }, 22.),
                        7,
                        if active { ACTIVE } else { FAINT },
                    );
                    center(&p, at, &count.to_string(), mono(13.), c);
                }
                if active {
                    p.rect_filled(rect(x + 4., r.bottom() - 3., width - 11., 3.), 1, MINT);
                }
                x += width;
                res.clicked()
            };
        for (tab, label, icon, width) in [
            (Tab::Current, "Current", PIN, 149.),
            (Tab::Collected, "Collected", FOLDER, 164.),
        ] {
            let active = matches!(self.page, Page::Waypoints) && self.tab == tab;
            if tab_button(
                label,
                icon,
                active,
                width,
                Some(self.vault.marks(tab).len()),
            ) {
                self.page = Page::Waypoints;
                if self.tab != tab {
                    self.tab = tab;
                    self.rebuild();
                }
            }
        }
        if tab_button(
            "Utility",
            TOOLS,
            matches!(self.page, Page::Utility(_)),
            102.,
            None,
        ) {
            self.show_utility();
        }
        if tab_button(
            "Preset",
            "\u{E7F4}",
            matches!(self.page, Page::Preset(_)),
            105.,
            None,
        ) {
            self.show_presets();
        }
        let x = r.right() - 24.;
        if button(
            ui,
            rect(x - 217., y - 19., 38., 38.),
            "reload",
            RELOAD,
            "",
            Kind::Quiet,
        )
        .on_hover_text("Reload game settings, waypoints and history  •  F5")
        .clicked()
        {
            self.reload();
        }
        if button(
            ui,
            rect(x - 174., y - 19., 38., 38.),
            "settings",
            GEAR,
            "",
            Kind::Quiet,
        )
        .on_hover_text("Settings")
        .clicked()
        {
            self.dialog = Some(Dialog::Settings);
        }
        line(&p, x - 124., y - 14., x - 124., y + 14., LINE);
        if button(
            ui,
            rect(x - 108., y - 19., 108., 38.),
            "import",
            IMPORT,
            "Import",
            Kind::Primary,
        )
        .on_hover_text("Import an INI or backup into Collected")
        .clicked()
        {
            self.import();
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let (x, y, w) = (r.left(), r.top(), r.width());
        txt(&p, pos2(x + 2., y + 16.), "Maps", strong(22.), TEXT);
        p.text(
            pos2(r.right(), y + 17.),
            Align2::RIGHT_CENTER,
            self.regions.len().to_string(),
            mono(15.),
            MUTED,
        );
        let area = rect(x, y + 43., w, r.height() - 144.);
        let mut child = ui.new_child(UiBuilder::new().id_salt("maps").max_rect(area));
        child.set_clip_rect(area);
        ScrollArea::vertical()
            .id_salt("regions")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                for i in 0..self.regions.len() {
                    let (card, resp) = ui.allocate_exact_size(vec2(w, 85.), Sense::click());
                    if !ui.is_rect_visible(card) {
                        continue;
                    }
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                    if resp.clicked() && self.map != i {
                        self.change_map(i);
                    }
                    let region = &self.regions[i];
                    let p = ui.painter();
                    let active = i == self.map;
                    let hovered = resp.hovered();
                    p.rect_filled(card, 9, FAINT);
                    if let Some(texture) = self.chart.image(ui.ctx(), region) {
                        let uv = rect(0., 0.24, 1., 0.52);
                        p.add(
                            eframe::egui::epaint::RectShape::filled(
                                card,
                                9,
                                if active || hovered {
                                    Color32::WHITE
                                } else {
                                    rgb(182, 189, 201)
                                },
                            )
                            .with_texture(texture, uv),
                        );
                    }
                    let tint = if active {
                        rgb(10, 38, 43)
                    } else {
                        rgb(11, 19, 29)
                    };
                    let mut shade = Mesh::default();
                    for (offset, alpha) in [(0., 1.), (0.29, 0.93), (0.76, 0.50), (1., 0.07)] {
                        let color = tint.gamma_multiply(alpha);
                        shade.colored_vertex(pos2(card.left() + w * offset, card.top()), color);
                        shade.colored_vertex(pos2(card.left() + w * offset, card.bottom()), color);
                    }
                    for j in [0, 2, 4] {
                        shade.add_triangle(j, j + 1, j + 2);
                        shade.add_triangle(j + 1, j + 2, j + 3);
                    }
                    p.add(shade);
                    p.rect_filled(card, 9, Color32::from_black_alpha(48));
                    let stroke = if active {
                        MINT
                    } else if hovered {
                        MUTED
                    } else {
                        LINE
                    };
                    p.rect_stroke(
                        card,
                        9,
                        Stroke::new(if active { 2_f32 } else { 1_f32 }, stroke),
                        StrokeKind::Inside,
                    );
                    let name = rect(x + 15., card.top() + 14., w - 27., 29.);
                    clipped(p, name, &region.name, strong(18.), TEXT);
                    let cap = quantity(region.indices.len(), "waypoint");
                    txt(
                        p,
                        pos2(x + 16., card.top() + 56.),
                        &cap,
                        regular(14.),
                        if active { MINT } else { rgb(207, 220, 232) },
                    );
                    resp.on_hover_text(&region.key);
                }
            });
        let bottom = r.bottom();
        line(&p, x, bottom - 90., r.right(), bottom - 90., LINE);
        let now = self.vault.marks(Tab::Current).len();
        let kind = if now > 0 {
            Kind::Normal
        } else {
            Kind::Disabled
        };
        if button(
            ui,
            rect(x, bottom - 74., w, 39.),
            "copy-all",
            COPY,
            "Copy all",
            kind,
        )
        .on_hover_text("Copy all current waypoints on every map to Collected")
        .clicked()
        {
            self.perform(Tab::Current, Action::Copy, (0..now).collect());
        }
        center(
            &p,
            pos2(r.center().x, bottom - 15.),
            "All maps to Collected",
            regular(13.),
            MUTED,
        );
    }

    fn footer(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r, 0, TOP);
        line(&p, 0., r.top(), r.right(), r.top(), LINE);
        let y = r.center().y;
        if self.file_changed {
            p.rect_filled(r, 0, rgb(54, 41, 26));
            glyph(&p, pos2(27., y), RELOAD, 15., AMBER);
            txt(
                &p,
                pos2(47., y),
                "Game settings changed on disk. Click to reload or press F5 before continuing.",
                strong(14.),
                AMBER,
            );
            if hit(ui, r, "reload-changed").clicked() {
                self.reload();
            }
            return;
        }
        let game_file = self.vault.path.as_deref();
        let error = self.vault.load_error.is_some();
        let invalid = self.vault.doc.as_ref().map_or(0, |d| d.invalid.len());
        let dot = if error {
            RED
        } else if invalid > 0 {
            AMBER
        } else if game_file.is_none() {
            MUTED
        } else {
            MINT
        };
        p.circle_filled(pos2(27., y), 4., dot);
        let name = if game_file.is_none() {
            "No game file selected".into()
        } else if error {
            "Choose game file".into()
        } else if invalid > 0 {
            format!("{invalid} invalid lines • Settings")
        } else {
            game_file
                .and_then(|path| path.file_name())
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        };
        clipped(
            &p,
            rect(42., r.top(), 215., r.height()),
            &name,
            strong(13.),
            if error || invalid > 0 { dot } else { MUTED },
        );
        let middle = rect(260., r.top(), r.width() - 474., r.height());
        if let Some((msg, until)) = &self.notice
            && *until > Instant::now()
        {
            p.rect_filled(r, 0, ACTIVE);
            glyph(&p, pos2(28., y), CHECK, 15., MINT);
            clipped(
                &p,
                rect(48., r.top(), r.width() - 270., r.height()),
                msg,
                strong(14.),
                TEXT,
            );
            ui.ctx()
                .request_repaint_after(until.saturating_duration_since(Instant::now()));
        } else if let Some(folder) = game_file.and_then(|path| path.parent()) {
            clipped(&p, middle, &folder.display().to_string(), mono(12.5), DIM);
        }
        let hint = game_file.map_or_else(
            || "Choose a game file in Settings".into(),
            |path| path.display().to_string(),
        );
        if hit(ui, r, "file-path").on_hover_text(hint).clicked() {
            self.dialog = Some(Dialog::Settings);
        }
        p.text(
            pos2(r.right() - 24., y),
            Align2::RIGHT_CENTER,
            "SQLite  •  Local storage",
            regular(13.),
            MUTED,
        );
    }

    fn empty(&mut self, ui: &mut Ui, r: Rect) {
        let c = r.center();
        paint(ui.painter(), r, 12, PANEL, LINE);
        let missing = self.tab == Tab::Current && self.vault.doc.is_none();
        let (title, description, label) = if self.tab == Tab::Collected {
            (
                "Your collection is empty",
                "Copy all current maps or import waypoints from a saved INI.",
                "Import file",
            )
        } else if missing {
            (
                "Connect your game file",
                "Choose GameUserSettings.ini to manage your current waypoints.",
                "Choose file",
            )
        } else {
            (
                "No current waypoints",
                "Copy or move waypoints from your local collection to this file.",
                "Open Collected",
            )
        };
        glyph(
            ui.painter(),
            c - vec2(0., 99.),
            if missing { GEAR } else { FOLDER },
            44.,
            MINT,
        );
        center(ui.painter(), c - vec2(0., 36.), title, strong(25.), TEXT);
        center(
            ui.painter(),
            c + vec2(0., 4.),
            description,
            regular(16.),
            MUTED,
        );
        if button(
            ui,
            box_at(c + vec2(0., 62.), 166., 40.),
            "empty-action",
            "",
            label,
            Kind::Primary,
        )
        .clicked()
        {
            if self.tab == Tab::Collected {
                self.import();
            } else if missing {
                self.choose();
            } else {
                self.tab = Tab::Collected;
                self.rebuild();
            }
        }
    }

    fn view(&mut self, ui: &mut Ui, r: Rect) {
        match self.page {
            Page::Utility(_) => return self.utility_view(ui, r),
            Page::Preset(_) => return self.preset_view(ui, r),
            Page::Waypoints => (),
        }
        let side = (r.width() * 0.16).clamp(178., 236.);
        if !self.chart.expanded {
            self.sidebar(ui, rect(r.left(), r.top(), side, r.height()));
        }
        let mut body = r;
        if !self.chart.expanded {
            body.min.x += side + 20.;
        }
        if self.regions.is_empty() {
            self.empty(ui, body);
            return;
        }
        let (chart_r, visible) = if !self.chart.expanded {
            let width = (body.width() * 0.43).clamp(360., 575.);
            let list = rect(body.left(), body.top(), width, body.height());
            let visible = self.list(ui, list);
            (
                Rect::from_min_max(pos2(list.right() + 16., body.top()), body.max),
                visible,
            )
        } else {
            (body, self.visible())
        };
        if self.regions.is_empty() {
            return;
        }
        let chart = rect(
            chart_r.left(),
            chart_r.top(),
            chart_r.width(),
            chart_r.height() - 105.,
        );
        if let Some(i) = self.chart.show(
            ui,
            chart,
            &self.regions[self.map],
            self.vault.marks(self.tab),
            &visible,
            &self.selected,
        ) {
            self.select(ui.ctx(), i, &visible, false);
            self.scroll_to = Some(i);
        }
        self.details_bar(
            ui,
            rect(chart.left(), chart.bottom() + 12., chart.width(), 93.),
            &visible,
        );
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.render(ctx);
    }
}

impl App {
    fn render(&mut self, ctx: &Context) {
        let now = Instant::now();
        if let Err(e) = self.barrier.poll(ctx, &self.vault) {
            self.error(e);
        }
        if ctx.input(|i| i.focused) {
            if now >= self.next_check {
                self.file_changed = self
                    .vault
                    .doc
                    .as_ref()
                    .zip(self.vault.path.as_deref())
                    .is_some_and(|(doc, path)| doc.unchanged(path).is_err())
                    || matches!(&self.page, Page::Preset(page) if page.engine_changed());
                self.next_check = now + Duration::from_secs(3);
            }
            ctx.request_repaint_after(self.next_check.saturating_duration_since(now));
        }
        if self.dialog.is_none() {
            if ctx.input(|i| i.key_pressed(Key::F5)) {
                self.reload();
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.chart.expanded = false;
            }
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                self.header(ui, rect(0., 0., r.width(), 77.));
                self.view(ui, rect(23., 97., r.width() - 46., r.height() - 153.));
                self.footer(ui, rect(0., r.bottom() - 35., r.width(), 35.));
            });
        self.modal(ctx);
    }
}
