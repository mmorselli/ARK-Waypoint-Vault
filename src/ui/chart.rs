use super::style::*;
use crate::{maps::Region, mark::Mark};
use eframe::egui::*;
use std::collections::{HashMap, HashSet};

pub struct Chart {
    textures: HashMap<String, TextureHandle>,
    zoom: f32,
    pan: Vec2,
    reveal: Option<[f64; 2]>,
    grid: bool,
    labels: bool,
    pub expanded: bool,
}
impl Default for Chart {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            zoom: 1.,
            pan: Vec2::ZERO,
            reveal: None,
            grid: true,
            labels: true,
            expanded: false,
        }
    }
}
impl Chart {
    pub fn reset(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.reveal = None;
    }

    pub fn reveal(&mut self, position: [f64; 2]) {
        self.reveal = Some(position);
    }
    pub fn image(&mut self, ctx: &Context, region: &Region) -> Option<TextureId> {
        let bytes = region.artwork?;
        if let Some(texture) = self.textures.get(&region.name) {
            return Some(texture.id());
        }
        let img = image::load_from_memory(bytes).ok()?.into_rgba8();
        let data = ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        );
        let tex = ctx.load_texture(&region.name, data, TextureOptions::LINEAR);
        let id = tex.id();
        self.textures.insert(region.name.clone(), tex);
        Some(id)
    }

    fn rescale(&mut self, at: Vec2, factor: f32) {
        let old = self.zoom;
        self.zoom = (old * factor).clamp(1., 16.);
        self.pan = at + (self.pan - at) * (self.zoom / old);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        region: &Region,
        marks: &[Mark],
        visible: &[usize],
        selected: &HashSet<usize>,
    ) -> Option<usize> {
        let p = ui.painter().clone();
        paint(&p, r, 12, PANEL, LINE);
        let (x, y, w) = (r.left(), r.top(), r.width());
        let action_x = r.right() - 132.;
        clipped(
            &p,
            rect(x + 20., y + 4., w - 165., 32.),
            &region.name,
            strong(21.),
            TEXT,
        );
        let sub = if region.artwork.is_none() {
            format!("{}  /  Local XY grid", region.key)
        } else {
            region.key.clone()
        };
        clipped(
            &p,
            rect(x + 20., y + 32., w - 165., 22.),
            &sub,
            mono(13.),
            MUTED,
        );
        for (i, (icon, enabled, tip)) in [
            (GRID, self.grid, "Toggle grid"),
            (LABEL, self.labels, "Toggle names"),
            (
                if self.expanded { RESTORE } else { EXPAND },
                self.expanded,
                "Expand or restore map",
            ),
        ]
        .iter()
        .enumerate()
        {
            let btn = rect(action_x + i as f32 * 40., y + 14., 34., 34.);
            if button(
                ui,
                btn,
                tip,
                icon,
                "",
                if *enabled {
                    Kind::Selected
                } else {
                    Kind::Quiet
                },
            )
            .on_hover_text(*tip)
            .clicked()
            {
                match i {
                    0 => self.grid = !self.grid,
                    1 => self.labels = !self.labels,
                    _ => self.expanded = !self.expanded,
                }
            }
        }

        let canvas = Rect::from_min_max(
            pos2(x + 1., y + 62.),
            pos2(r.right() - 1., r.bottom() - 46.),
        );
        let response = ui.interact(canvas, ui.id().with("chart"), Sense::click_and_drag());
        let pointer = response.hover_pos();
        if let Some(loc) = pointer {
            let scroll = ui.input(|s| s.smooth_scroll_delta.y);
            if scroll != 0. {
                self.rescale(loc - canvas.center(), (scroll * 0.004).exp());
            }
        }
        if response.dragged() {
            self.pan += response.drag_delta();
        }
        let base = canvas.width().min(canvas.height());
        let side = base * self.zoom;
        if let Some([lon, lat]) = self.reveal.take() {
            let offset = vec2(lon as f32 - 0.5, lat as f32 - 0.5) * side;
            if !canvas
                .shrink(35.)
                .contains(canvas.center() + self.pan + offset)
            {
                self.pan = -offset;
            }
        }
        let edge = vec2(
            (side - canvas.width()).max(0.),
            (side - canvas.height()).max(0.),
        ) * 0.5;
        self.pan = self.pan.clamp(-edge, edge);
        let world = box_at(canvas.center() + self.pan, side, side);
        p.rect_filled(canvas, 0, rgb(9, 17, 25));
        let map_p = p.with_clip_rect(canvas);
        if let Some(tex) = self.image(ui.ctx(), region) {
            // Extend a dim version of the chart into any unused side margins.
            let outer = canvas.width().max(canvas.height());
            map_p.image(
                tex,
                box_at(canvas.center(), outer, outer),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                rgb(32, 44, 55),
            );
            map_p.image(
                tex,
                world,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                rgb(215, 228, 237),
            );
        } else {
            map_p.rect_filled(world, 0, rgb(21, 43, 56));
        }
        let m = map_p.with_clip_rect(world.intersect(canvas));
        if self.grid {
            let count = if self.zoom >= 4. {
                50
            } else if self.zoom >= 1.8 {
                20
            } else {
                10
            };
            for i in 1..count {
                let t = i as f32 / count as f32;
                let gx = world.left() + side * t;
                let gy = world.top() + side * t;
                let c = Color32::from_black_alpha(65);
                line(&m, gx, world.top(), gx, world.bottom(), c);
                line(&m, world.left(), gy, world.right(), gy, c);
                if region.artwork.is_some() {
                    let s = (i * 100 / count).to_string();
                    for at in [
                        pos2(gx, canvas.top().max(world.top()) + 11.),
                        pos2(canvas.left().max(world.left()) + 13., gy),
                    ] {
                        m.rect_filled(box_at(at, 20., 15.), 3, Color32::from_black_alpha(132));
                        center(&m, at, &s, mono(11.5), Color32::WHITE);
                    }
                }
            }
        }
        let xy = |i: usize| {
            let [u, v] = region.position(&marks[i]);
            world.min + vec2(u as f32, v as f32) * side
        };
        let mut pins: Vec<_> = visible
            .iter()
            .copied()
            .filter(|&i| world.contains(xy(i)) && canvas.expand(18.).contains(xy(i)))
            .collect();
        let hover = pointer.and_then(|mouse| {
            pins.iter()
                .map(|&i| (i, (xy(i) - vec2(0., 12.)).distance(mouse)))
                .filter(|(_, d)| *d < 15.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        pins.sort_by_key(|i| (Some(*i) == hover, selected.contains(i)));
        let mut hover = hover;
        let mut taken: Vec<_> = pins
            .iter()
            .map(|i| box_at(xy(*i) - vec2(0., 12.), 22., 28.))
            .collect();
        for &i in pins.iter().rev() {
            let active = selected.contains(&i) || Some(i) == hover;
            if !self.labels && !active {
                continue;
            }
            let tip = xy(i);
            let name = marks[i].label();
            let width = (m.layout_no_wrap(name.into(), strong(13.), TEXT).size().x + 18.).min(185.);
            let mut candidates = Vec::new();
            for offset in [
                vec2(0., -43.),
                vec2(width / 2. + 18., -12.),
                vec2(-width / 2. - 18., -12.),
                vec2(0., 17.),
            ] {
                let b = box_at(tip + offset, width, 23.);
                if canvas.shrink(2.).contains_rect(b) {
                    candidates.push(b);
                }
            }
            let best = candidates
                .iter()
                .find(|r| !taken.iter().any(|b| r.intersects(*b)))
                .or_else(|| if active { candidates.first() } else { None });
            if let Some(&b) = best {
                if hover.is_none() && pointer.is_some_and(|pt| b.contains(pt)) {
                    hover = Some(i);
                }
                let active = active || hover == Some(i);
                taken.push(b.expand(2.));
                paint(
                    &map_p,
                    b,
                    5,
                    Color32::from_black_alpha(212),
                    if active {
                        MINT
                    } else {
                        Color32::from_white_alpha(55)
                    },
                );
                clipped(
                    &map_p,
                    b.shrink2(vec2(8., 0.)),
                    name,
                    strong(13.),
                    if active { MINT } else { TEXT },
                );
            }
        }
        for i in pins {
            let [r, g, b] = marks[i].color;
            let col = rgb(r.max(32), g.max(32), b.max(32));
            pin(
                &map_p,
                xy(i),
                col,
                if Some(i) == hover { 12. } else { 9. },
                selected.contains(&i),
            );
        }
        let dragging = response.dragged();
        let response = response.on_hover_and_drag_cursor(if hover.is_some() {
            CursorIcon::PointingHand
        } else if dragging {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });
        if response.double_clicked()
            && let Some(at) = pointer
        {
            self.rescale(at - canvas.center(), 2.);
            self.pan += canvas.center() - at;
        }
        let bottom = r.bottom() - 23.;
        if button(
            ui,
            box_at(pos2(x + 26., bottom), 30., 30.),
            "minus",
            "\u{E738}",
            "",
            Kind::Quiet,
        )
        .on_hover_text("Zoom out")
        .clicked()
        {
            self.rescale(Vec2::ZERO, 0.8);
        }
        center(
            &p,
            pos2(x + 69., bottom),
            &format!("{:.0}%", self.zoom * 100.),
            mono(14.),
            TEXT,
        );
        if button(
            ui,
            box_at(pos2(x + 112., bottom), 30., 30.),
            "plus",
            "\u{E710}",
            "",
            Kind::Quiet,
        )
        .on_hover_text("Zoom in")
        .clicked()
        {
            self.rescale(Vec2::ZERO, 1.25);
        }
        if button(
            ui,
            box_at(pos2(x + 151., bottom), 30., 30.),
            "reset",
            TARGET,
            "",
            Kind::Quiet,
        )
        .on_hover_text("Fit map")
        .clicked()
        {
            self.reset();
        }
        let outside = visible.iter().filter(|&&i| !world.contains(xy(i))).count();
        let caption =
            if let Some(at) = pointer.filter(|&s| world.contains(s) && region.artwork.is_some()) {
                let Vec2 { x: lon, y: lat } = (at - world.min) / side * 100.;
                format!("LAT {lat:.1}   LON {lon:.1}")
            } else if outside > 0 {
                format!("{outside} beyond map bounds")
            } else if region.artwork.is_none() {
                "Auto-fit • world coordinates".to_owned()
            } else {
                "ARK Wiki  /  ASA".to_owned()
            };
        p.text(
            pos2(r.right() - 16., bottom),
            Align2::RIGHT_CENTER,
            caption,
            mono(13.),
            if outside > 0 { AMBER } else { MUTED },
        );
        if response.clicked() { hover } else { None }
    }
}
