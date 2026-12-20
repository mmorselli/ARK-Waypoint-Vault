use eframe::egui::*;
use std::sync::Arc;
pub const BG: Color32 = rgb(12, 18, 26);
pub const PANEL: Color32 = rgb(20, 29, 40);
pub const TOP: Color32 = rgb(16, 24, 34);
pub const LINE: Color32 = rgb(42, 56, 70);
pub const FAINT: Color32 = rgb(33, 46, 60);
pub const ACTIVE: Color32 = rgb(22, 59, 65);
pub const MINT: Color32 = rgb(74, 227, 209);
pub const TEXT: Color32 = rgb(237, 244, 249);
pub const MUTED: Color32 = rgb(156, 176, 194);
pub const DIM: Color32 = rgb(119, 144, 164);
pub const RED: Color32 = rgb(255, 131, 127);
pub const AMBER: Color32 = rgb(255, 194, 100);
pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const SEARCH: &str = "\u{E721}";
pub const GEAR: &str = "\u{E713}";
pub const TOOLS: &str = "\u{E90F}";
pub const SAVE: &str = "\u{E74E}";
pub const IMPORT: &str = "\u{E896}";
pub const EXPORT: &str = "\u{E898}";
pub const RELOAD: &str = "\u{E72C}";
pub const CLOSE: &str = "\u{E711}";
pub const COPY: &str = "\u{E8C8}";
pub const MOVE: &str = "\u{E8DE}";
pub const DELETE: &str = "\u{E74D}";
pub const FOLDER: &str = "\u{E8B7}";
pub const PIN: &str = "\u{E707}";
pub const EYE: &str = "\u{E7B3}";
pub const HIDE: &str = "\u{ED1A}";
pub const GRID: &str = "\u{E80A}";
pub const INFO: &str = "\u{E946}";
pub const LABEL: &str = "\u{E8EC}";
pub const TARGET: &str = "\u{E81D}";
pub const SORT: &str = "\u{E8CB}";
pub const CHECK: &str = "\u{E73E}";
pub const EXPAND: &str = "\u{E740}";
pub const RESTORE: &str = "\u{E73F}";

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("Fonts");
    for (key, file, family) in [
        ("ui", "segoeui.ttf", FontFamily::Proportional),
        ("strong", "seguisb.ttf", FontFamily::Name("strong".into())),
        ("mono", "consola.ttf", FontFamily::Monospace),
        ("icons", "segmdl2.ttf", FontFamily::Name("icons".into())),
    ] {
        let mut list = fonts
            .families
            .get(&family)
            .unwrap_or(&fonts.families[&FontFamily::Proportional])
            .clone();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(key.to_owned(), Arc::new(FontData::from_owned(bytes)));
            list.insert(0, key.into());
        }
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.selection.bg_fill = ACTIVE;
    v.selection.stroke = Stroke::new(1_f32, MINT);
    v.override_text_color = Some(TEXT);
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1_f32, LINE);
    v.panel_fill = BG;
    v.extreme_bg_color = BG;
    v.hyperlink_color = MINT;
    v.widgets.inactive.bg_fill = FAINT;
    v.widgets.hovered.bg_fill = LINE;
    v.widgets.active.bg_fill = ACTIVE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, LINE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.interaction.tooltip_grace_time = 0.;
        s.interaction.tooltip_delay = 0.5;
        s.text_styles.insert(TextStyle::Body, regular(15.));
        s.text_styles.insert(TextStyle::Button, strong(15.));
        s.text_styles.insert(TextStyle::Heading, strong(23.));
        s.text_styles.insert(TextStyle::Monospace, mono(14.));
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.scroll.bar_width = 6.;
    });
}
pub fn regular(s: f32) -> FontId {
    FontId::proportional(s)
}
pub fn strong(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("strong".into()))
}
pub fn mono(s: f32) -> FontId {
    FontId::monospace(s)
}
fn symbol(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("icons".into()))
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn box_at(center: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(center, vec2(w, h))
}
pub fn paint(p: &Painter, r: Rect, rad: u8, color: Color32, border: Color32) {
    p.rect(
        r,
        rad,
        color,
        Stroke::new(1_f32, border),
        StrokeKind::Inside,
    );
}
pub fn line(p: &Painter, x: f32, y: f32, x2: f32, y2: f32, c: Color32) {
    p.line_segment([pos2(x, y), pos2(x2, y2)], Stroke::new(1_f32, c));
}
pub fn txt(p: &Painter, at: Pos2, text: &str, f: FontId, c: Color32) {
    p.text(at, Align2::LEFT_CENTER, text, f, c);
}
pub fn center(p: &Painter, at: Pos2, text: &str, f: FontId, c: Color32) {
    p.text(at, Align2::CENTER_CENTER, text, f, c);
}
pub fn glyph(p: &Painter, at: Pos2, icon: &str, size: f32, c: Color32) {
    center(p, at, icon, symbol(size), c);
}
pub fn clipped(p: &Painter, r: Rect, text: &str, f: FontId, c: Color32) {
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(text.to_owned(), f, c);
    job.wrap.max_width = r.width().max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    p.with_clip_rect(r)
        .galley(r.left_center() - vec2(0., galley.size().y * 0.5), galley, c);
}
pub fn hit(ui: &mut Ui, r: Rect, id: impl std::hash::Hash) -> Response {
    ui.interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
    Selected,
    Danger,
    Disabled,
}
impl Kind {
    pub fn enabled(self, enabled: bool) -> Self {
        if enabled { self } else { Self::Disabled }
    }
}
pub fn button(ui: &mut Ui, r: Rect, id: &str, icon: &str, label: &str, kind: Kind) -> Response {
    let res = if kind == Kind::Disabled {
        ui.interact(r, ui.id().with(id), Sense::hover())
    } else {
        hit(ui, r, id)
    };
    let hovered = res.hovered();
    let (fill, stroke, fg) = match kind {
        Kind::Primary => (
            if hovered { rgb(117, 244, 223) } else { MINT },
            Color32::TRANSPARENT,
            rgb(6, 35, 38),
        ),
        Kind::Normal => (if hovered { LINE } else { FAINT }, rgb(53, 70, 86), TEXT),
        Kind::Selected => (ACTIVE, Color32::TRANSPARENT, MINT),
        Kind::Quiet => (
            if hovered { LINE } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
            if hovered { TEXT } else { MUTED },
        ),
        Kind::Danger => (
            if hovered {
                rgb(91, 44, 50)
            } else {
                rgb(52, 36, 45)
            },
            rgb(89, 53, 64),
            RED,
        ),
        Kind::Disabled => (TOP, FAINT, rgb(81, 102, 120)),
    };
    let p = ui.painter();
    paint(p, r, 7, fill, stroke);
    let font = strong(15.);
    if label.is_empty() {
        glyph(p, r.center(), icon, 16., fg);
    } else if icon.is_empty() {
        center(p, r.center(), label, font, fg);
    } else {
        let w = p.layout_no_wrap(label.into(), font.clone(), fg).size().x;
        let x = r.center().x - (w + 23.) * 0.5;
        glyph(p, pos2(x + 7., r.center().y), icon, 15., fg);
        txt(p, pos2(x + 23., r.center().y - 1.), label, font, fg);
    }
    res
}
pub fn checkbox(p: &Painter, pos: Pos2, checked: bool, partial: bool, hovered: bool) {
    let color = if checked || partial {
        MINT
    } else if hovered {
        TEXT
    } else {
        rgb(85, 106, 125)
    };
    paint(
        p,
        box_at(pos, 16., 16.),
        4,
        if checked || partial { MINT } else { TOP },
        color,
    );
    if checked {
        glyph(p, pos, CHECK, 12., BG);
    } else if partial {
        line(p, pos.x - 4., pos.y, pos.x + 4., pos.y, BG);
    }
}

pub fn pin(p: &Painter, tip: Pos2, color: Color32, scale: f32, selected: bool) {
    let c = tip - vec2(0., scale * 1.65);
    if selected {
        p.circle_filled(c, scale * 1.9, Color32::from_black_alpha(95));
        p.circle_stroke(c, scale * 1.65, Stroke::new(2_f32, MINT));
    }
    for (extra, fill) in [(1.8, rgb(11, 21, 30)), (0., color)] {
        let r = scale + extra;
        p.circle_filled(c, r, fill);
        p.add(Shape::convex_polygon(
            vec![
                c + vec2(-r * 0.8, r * 0.6),
                c + vec2(r * 0.8, r * 0.6),
                tip + vec2(0., extra * 1.6),
            ],
            fill,
            Stroke::NONE,
        ));
    }
    p.circle_filled(c, scale * 0.42, BG);
    if selected {
        p.circle_filled(c, scale * 0.24, Color32::WHITE);
    }
}
