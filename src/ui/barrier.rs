use super::*;
use crate::barrier::{Calculator, Server, Status, duration, total};

pub(super) const TITLE: &str = "Dragontopia Elemental Island barrier calculator";

pub(super) fn launcher(ui: &mut Ui, area: Rect) -> Response {
    let response = hit(ui, area, "barrier-calculator");
    let p = ui.painter();
    let border = if response.hovered() { MINT } else { LINE };
    paint(p, area, 12, PANEL, border);
    let y = area.center().y;
    let icon = pos2(area.left() + 41., y);
    p.rect_filled(box_at(icon, 42., 42.), 10, ACTIVE);
    glyph(p, icon, "\u{E8EF}", 21., MINT);
    let x = area.left() + 76.;
    txt(p, pos2(x, y - 14.), TITLE, strong(18.), TEXT);
    txt(
        p,
        pos2(x, y + 14.),
        "Check when the barrier opens or closes.",
        regular(15.),
        MUTED,
    );
    glyph(p, pos2(area.right() - 28., y), "\u{E76C}", 16., MINT);
    response
}

fn input(ui: &mut Ui, label: &str, value: &mut String) -> Rect {
    ui.spacing_mut().item_spacing.y = 5.;
    let caption = ui.colored_label(MUTED, label);
    let margin = Margin::symmetric(10, 7);
    let mut edit = TextEdit::singleline(value)
        .id_salt(label)
        .font(mono(17.))
        .margin(margin)
        .desired_width(f32::INFINITY)
        .show(ui);
    if edit.response.gained_focus() {
        let range = text::CCursorRange::two(
            text::CCursor::new(0),
            text::CCursor::new(value.chars().count()),
        );
        edit.state.cursor.set_char_range(Some(range));
        edit.state.store(ui.ctx(), edit.response.id);
    }
    edit.response.labelled_by(caption.id).rect + margin
}

fn day_input(ui: &mut Ui, calculator: &mut Calculator) {
    let field = ui
        .scope(|ui| {
            ui.set_width(ui.available_width() - 40.);
            input(ui, "In-game day", &mut calculator.day)
        })
        .inner;
    let arrows = rect(field.right() + 4., field.top(), 36., field.height());
    let (up, down) = arrows.split_top_bottom_at_fraction(0.5);
    let day = calculator.day_number();
    for (area, icon, hint, step) in [
        (up, "\u{E70E}", "Next day", 1),
        (down, "\u{E70D}", "Previous day", -1),
    ] {
        let next = day.and_then(|n| n.checked_add_signed(step));
        let kind = Kind::Normal.enabled(next.is_some());
        if button(ui, area, hint, icon, "", kind)
            .on_hover_text(hint)
            .clicked()
            && let Some(next) = next
        {
            calculator.day = next.to_string();
            ui.ctx().request_repaint();
        }
    }
}

pub(super) fn show(ui: &mut Ui, calculator: &mut Calculator) {
    ui.columns(2, |cols| {
        day_input(&mut cols[0], calculator);
        input(&mut cols[1], "In-game time (HH:MM)", &mut calculator.time);
    });
    ui.collapsing("Server settings (optional)", |ui| {
        let server = &mut calculator.server;
        ui.columns(2, |cols| {
            input(&mut cols[0], "Cycle length (days)", &mut server.period);
            input(&mut cols[1], "Open duration (days)", &mut server.duration);
        });
        ui.columns(2, |cols| {
            input(&mut cols[0], "Opening reference (day)", &mut server.anchor);
            input(
                &mut cols[1],
                "Real minutes per game day",
                &mut server.minutes_per_day,
            );
        });
        ui.horizontal(|ui| {
            ui.colored_label(MUTED, "A reference of 4.5 means day 4 at noon.");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .link(RichText::new("Reset defaults").color(MINT))
                    .clicked()
                {
                    *server = Server::default();
                }
            });
        });
    });
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 144.), Sense::hover());
    match calculator.status() {
        Ok(status) => result(ui.painter(), area, status),
        Err(message) => {
            paint(ui.painter(), area, 9, TOP, LINE);
            center(ui.painter(), area.center(), message, regular(15.), AMBER);
        }
    }
}

fn result(p: &Painter, area: Rect, status: Status) {
    let (label, verb, color, fill) = if status.open {
        ("Barrier open", "Closes", MINT, ACTIVE)
    } else {
        ("Barrier closed", "Opens", RED, rgb(52, 36, 45))
    };
    paint(p, area, 9, TOP, LINE);
    let (x, y, right) = (area.left() + 16., area.top(), area.right() - 16.);
    p.rect_filled(rect(x, y + 13., 132., 30.), 7, fill);
    p.circle_filled(pos2(x + 15., y + 28.), 4., color);
    txt(p, pos2(x + 28., y + 27.), label, strong(15.), color);
    p.text(
        pos2(right, y + 27.),
        Align2::RIGHT_CENTER,
        format!(
            "{verb} on day {} at {}",
            status.event_day, status.event_time
        ),
        strong(17.),
        TEXT,
    );
    line(p, x, y + 56., right, y + 56., LINE);
    let rows = [
        (
            "In-game time left",
            duration(status.days_left * 1440.),
            total(status.days_left, 2, "days"),
        ),
        (
            "Estimated real time",
            duration(status.real_minutes),
            total(status.real_minutes, 1, "min"),
        ),
    ];
    for (i, (name, value, total)) in rows.into_iter().enumerate() {
        let cy = y + 81. + i as f32 * 35.;
        txt(p, pos2(x, cy - 1.), name, regular(15.), MUTED);
        let total_rect = p.text(
            pos2(right, cy),
            Align2::RIGHT_CENTER,
            total,
            mono(14.),
            MUTED,
        );
        clipped(
            p,
            rect(x + 161., cy - 13., total_rect.left() - x - 169., 26.),
            &value,
            mono(17.),
            TEXT,
        );
    }
}
