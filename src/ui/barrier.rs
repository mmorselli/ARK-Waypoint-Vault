use super::*;
use crate::barrier::{Clock, DEFAULT_OPEN_DAYS, Rate, Settings, Window, server::Feed, split_time};
use chrono::{DateTime, Local, Utc};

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

#[derive(Default)]
pub(super) struct Calculator {
    pub server: String,
    pub day: String,
    pub hour: String,
    pub minute: String,
    pub settings: Settings,
    pub clock: Clock,
    initialized: bool,
    feed: Option<Feed>,
    start_at: Option<Instant>,
    issue: Option<&'static str>,
    pending: bool,
    last_edit: Option<Instant>,
}

fn timestamp() -> f64 {
    Utc::now().timestamp_millis() as f64 / 1000.
}

impl Calculator {
    pub fn open(&mut self, vault: &mut Vault) -> Result<()> {
        self.settings.clone_from(&vault.barrier_settings);
        if !self.initialized || self.server != vault.barrier_server {
            self.server.clone_from(&vault.barrier_server);
            self.select(vault)?;
            self.initialized = true;
        }
        if self.server.is_empty() {
            self.day = vault.barrier_day.to_string();
        }
        self.pending = false;
        self.last_edit = None;
        Ok(())
    }

    fn server_number(&self) -> Option<u32> {
        self.server
            .parse()
            .ok()
            .filter(|&n: &u32| n > 0 && n.to_string() == self.server)
    }

    fn select(&mut self, vault: &mut Vault) -> Result<()> {
        self.feed = None;
        self.start_at = None;
        self.issue = None;
        self.clock = Clock::default();
        self.day.clear();
        self.hour.clear();
        self.minute.clear();
        self.pending = false;
        self.last_edit = None;
        if self.server_number().is_some() {
            self.clock = vault.select_barrier_server(&self.server)?;
            self.start_at = Some(Instant::now() + Duration::from_millis(550));
        } else if self.server.is_empty() {
            vault.select_barrier_server("")?;
            self.day = vault.barrier_day.to_string();
        } else {
            self.issue = Some("Enter a valid server number");
        }
        Ok(())
    }

    pub fn poll(&mut self, ctx: &Context, vault: &Vault) -> Result<()> {
        if let Some(start) = self.start_at {
            if Instant::now() < start {
                ctx.request_repaint_after(start.saturating_duration_since(Instant::now()));
                return Ok(());
            }
            self.start_at = None;
            if !cfg!(test)
                && let Some(number) = self.server_number()
            {
                let ctx = ctx.clone();
                self.feed = Some(Feed::start(number, move || ctx.request_repaint()));
            }
        }
        let Some(feed) = &self.feed else {
            return Ok(());
        };
        let old = self.clock;
        let rate = vault.barrier_settings.rate().unwrap();
        for update in feed.updates.try_iter() {
            match update {
                Ok(sample) => {
                    self.issue = None;
                    self.clock.observe(sample, rate);
                    if old.last.is_some_and(|s| s.day != sample.day) {
                        self.pending = false;
                        self.last_edit = None;
                    }
                }
                Err(message) => self.issue = Some(message),
            }
        }
        if old != self.clock {
            vault.save_barrier_clock(&self.clock)?;
        }
        Ok(())
    }

    fn display_time(&mut self, now: f64, rate: Rate) {
        let game = self.clock.time(now, rate);
        if !self.server.is_empty() {
            let day = game
                .map(|g| split_time(g).0)
                .or_else(|| self.clock.last.map(|s| s.day));
            self.day = day.map(|n| n.to_string()).unwrap_or_default();
        }
        if self.pending
            || self
                .last_edit
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
        {
            return;
        }
        if let Some(game) = game {
            let (day, seconds) = split_time(game);
            self.day = day.to_string();
            self.hour = format!("{:02}", seconds / 3600);
            self.minute = format!("{:02}", seconds / 60 % 60);
        } else {
            self.hour.clear();
            self.minute.clear();
        }
    }

    fn edit_time(&mut self, now: f64) -> Result<(), &'static str> {
        let day = self.day.parse::<u32>().map_err(|_| {
            if self.server.is_empty() {
                "Enter a whole day number."
            } else {
                "Waiting for the server day. Clear the server number to enter it manually."
            }
        })?;
        let hour = self.hour.parse::<u32>().ok().filter(|&n| n < 24);
        let minute = self.minute.parse::<u32>().ok().filter(|&n| n < 60);
        let (Some(h), Some(m)) = (hour, minute) else {
            return Err("Enter the in-game hour (00–23) and minute (00–59).");
        };
        self.clock.set(day, h, m, now);
        self.pending = false;
        Ok(())
    }

    fn hint(&self, ui: &mut Ui, now: f64, rate: Rate) {
        let (color, message) = if self.server.is_empty() {
            (
                MUTED,
                "Manual mode. Enter a server number to sync with ARK.",
            )
        } else if let Some(issue) = self.issue {
            let help = if self.clock.time(now, rate).is_some() {
                "Showing an estimate from the saved clock."
            } else {
                "Clear the server number for manual mode."
            };
            ui.colored_label(AMBER, format!("{issue}. {help}"));
            return;
        } else if self.clock.last.is_some_and(|s| !s.fresh(now)) {
            (
                AMBER,
                "Stale server data. Times are estimates until ARK updates.",
            )
        } else if self.clock.synchronized(now, rate) {
            (
                MINT,
                "Synced at in-game midnight. Adjust the time above if needed.",
            )
        } else if self.clock.time(now, rate).is_some() {
            (
                AMBER,
                "Estimated time. The clock syncs automatically at the next in-game midnight.",
            )
        } else {
            (
                MUTED,
                "Enter the in-game time once, or wait for automatic sync at in-game midnight.",
            )
        };
        ui.colored_label(color, message);
    }

    fn automatic_day(&self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 5.;
        ui.colored_label(MUTED, "In-game day");
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
        paint(ui.painter(), r, 4, TOP, LINE);
        let day = if self.day.is_empty() {
            "—"
        } else {
            &self.day
        };
        txt(
            ui.painter(),
            r.left_center() + vec2(10., 0.),
            day,
            mono(17.),
            TEXT,
        );
        ui.painter().text(
            r.right_center() - vec2(10., 0.),
            Align2::RIGHT_CENTER,
            "AUTO",
            strong(11.),
            MINT,
        );
        response.on_hover_ui(|ui| {
            if let Some(sample) = self.clock.last {
                ui.label(format!(
                    "ARK reported day {} at {} local time.",
                    sample.day,
                    local_label(sample.at)
                ));
            } else {
                ui.label("The official ARK server list supplies the day.");
            }
            ui.label("Clear the server number to edit the day manually.");
        });
    }

    fn parameters(&mut self, ui: &mut Ui) {
        ui.collapsing("Barrier settings", |ui| {
            let s = &mut self.settings;
            ui.columns(3, |cols| {
                input(&mut cols[0], "Base interval (days)", &mut s.base, "5");
                input(
                    &mut cols[1],
                    "Frequency multiplier",
                    &mut s.multiplier,
                    "1.66",
                );
                input(
                    &mut cols[2],
                    "Open duration (days)",
                    &mut s.open_days,
                    DEFAULT_OPEN_DAYS,
                )
                .on_hover_text("Total time open at the end of each cycle. The default includes the duration multiplier (1.5 × 1.66).");
            });
            ui.columns(3, |cols| {
                input(&mut cols[0], "Cycle start day", &mut s.start, "1");
                input(
                    &mut cols[1],
                    "Real min / game day",
                    &mut s.day_minutes,
                    "107.1",
                ).on_hover_text("Daylight lasts from 05:15 to 20:24 in game and takes two thirds of the real day.");
                if let Ok(schedule) = s.schedule() {
                    cols[2].colored_label(MUTED, "Effective cycle");
                    cols[2].label(
                        RichText::new(format!("{:.6} days", schedule.period_days()))
                            .font(mono(16.))
                            .color(MINT),
                    );
                }
            });
        });
    }

    pub fn show(&mut self, ui: &mut Ui, vault: &mut Vault) -> Result<()> {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let now = timestamp();
        let rate = vault.barrier_settings.rate().unwrap();
        self.display_time(now, rate);
        let mut changed = false;
        let mut switched = false;
        ui.columns(4, |cols| {
            switched = input(&mut cols[0], "Server no.", &mut self.server, "Manual")
                .on_hover_text(
                    "Clear the server number to enter the day manually and stop polling ARK.",
                )
                .changed();
            if self.server.is_empty() {
                changed |= stepper(&mut cols[1], "In-game day", &mut self.day, None);
            } else {
                self.automatic_day(&mut cols[1]);
            }
            changed |= stepper(&mut cols[2], "Hour", &mut self.hour, Some(24));
            changed |= stepper(&mut cols[3], "Minute", &mut self.minute, Some(60));
        });
        if switched {
            self.select(vault)?;
            ui.ctx().request_repaint();
        }
        let old = self.clock;
        if changed {
            self.pending = true;
            self.last_edit = Some(Instant::now());
        }
        let edit = if self.pending {
            self.edit_time(now)
        } else {
            Ok(())
        };
        self.hint(ui, now, rate);

        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 170.), Sense::hover());
        self.parameters(ui);
        let prediction = (|| {
            let schedule = self.settings.schedule()?;
            let rate = self.settings.rate()?;
            edit?;
            let Some(game) = self.clock.time(now, rate) else {
                return Err(if self.day.is_empty() && self.issue.is_none() {
                    "Getting the in-game day from ARK…"
                } else {
                    "Waiting for an in-game day and time."
                });
            };
            result(ui.painter(), area, schedule.window(game), game, now, rate);
            Ok(())
        })();
        if let Err(message) = prediction {
            paint(ui.painter(), area, 9, TOP, LINE);
            center(ui.painter(), area.center(), message, regular(15.), MUTED);
        }
        if self.server.is_empty() {
            if let Ok(day) = self.day.parse()
                && day != vault.barrier_day
            {
                vault.set_barrier_day(day)?;
            }
        } else if self.clock != old {
            vault.save_barrier_clock(&self.clock)?;
        }
        vault.set_barrier_settings(&self.settings)?;
        Ok(())
    }
}

fn input(ui: &mut Ui, label: &str, value: &mut String, hint: &str) -> Response {
    ui.spacing_mut().item_spacing.y = 5.;
    let caption = ui.colored_label(MUTED, label);
    let margin = Margin::symmetric(10, 7);
    let mut edit = TextEdit::singleline(value)
        .id(Id::new(("barrier", label)))
        .hint_text(hint)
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
    edit.response.labelled_by(caption.id)
}

fn stepper(ui: &mut Ui, label: &str, value: &mut String, wrap: Option<u32>) -> bool {
    let field = ui
        .scope(|ui| {
            ui.set_width(ui.available_width() - 40.);
            input(ui, label, value, "--")
        })
        .inner;
    let r = field.rect + Margin::symmetric(10, 7);
    let arrows = rect(r.right() + 4., r.top(), 36., r.height());
    let (up, down) = arrows.split_top_bottom_at_fraction(0.5);
    for (area, icon, direction, step) in [
        (up, "\u{E70E}", "Increase", 1),
        (down, "\u{E70D}", "Decrease", -1),
    ] {
        let next = match wrap {
            Some(m) => {
                let n = value.parse::<u32>().ok().filter(|&v| v < m);
                Some(match (n, step) {
                    (None, 1) => 0,
                    (None, _) => m - 1,
                    (Some(n), _) => (n + m).checked_add_signed(step).unwrap() % m,
                })
            }
            None => value
                .parse::<u32>()
                .ok()
                .and_then(|n| n.checked_add_signed(step)),
        };
        let hint = format!("{direction} {}", label.to_lowercase());
        if button(
            ui,
            area,
            &hint,
            icon,
            "",
            Kind::Normal.enabled(next.is_some()),
        )
        .on_hover_text(&hint)
        .clicked()
            && let Some(n) = next
        {
            *value = if wrap.is_some() {
                format!("{n:02}")
            } else {
                n.to_string()
            };
            ui.ctx().request_repaint();
            return true;
        }
    }
    field.changed()
}

fn duration(seconds: f64) -> String {
    let n = seconds.ceil() as u64;
    format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
}

fn game_label(game: f64) -> String {
    let (day, seconds) = split_time(game.round());
    format!("Day {day}  {}", duration(f64::from(seconds)))
}

fn local_label(at: f64) -> String {
    DateTime::from_timestamp(at.round() as i64, 0)
        .map(|date| {
            date.with_timezone(&Local)
                .format("%d %b  %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|| "—".into())
}

fn result(p: &Painter, area: Rect, window: Window, game: f64, now: f64, rate: Rate) {
    let (label, verb, event, color, fill) = if window.open {
        ("Barrier open", "Closes", window.end, MINT, ACTIVE)
    } else {
        (
            "Barrier closed",
            "Opens",
            window.start,
            RED,
            rgb(52, 36, 45),
        )
    };
    let remaining = rate.seconds_until(game, event);
    paint(p, area, 9, TOP, LINE);
    let (x, y, right) = (area.left() + 16., area.top(), area.right() - 16.);
    p.rect_filled(rect(x, y + 13., 132., 30.), 7, fill);
    p.circle_filled(pos2(x + 15., y + 28.), 4., color);
    txt(p, pos2(x + 28., y + 27.), label, strong(15.), color);
    p.text(
        pos2(right, y + 27.),
        Align2::RIGHT_CENTER,
        format!("{verb} in {} (real time)", duration(remaining)),
        strong(18.),
        TEXT,
    );
    line(p, x, y + 55., right, y + 55., LINE);
    let gx = x + 120.;
    txt(p, pos2(gx, y + 72.), "IN-GAME TIME", strong(12.), MUTED);
    p.text(
        pos2(right, y + 72.),
        Align2::RIGHT_CENTER,
        "YOUR LOCAL TIME",
        strong(12.),
        MUTED,
    );
    for (row, name, at) in [
        (
            0.,
            if window.open { "Opened" } else { "Opens" },
            window.start,
        ),
        (1., "Closes", window.end),
    ] {
        let cy = y + 96. + row * 25.;
        let c = if at == event { MINT } else { TEXT };
        txt(p, pos2(x, cy), name, strong(15.), c);
        txt(p, pos2(gx, cy), &game_label(at), mono(16.), c);
        let local = local_label(now + rate.seconds_until(game, at));
        p.text(pos2(right, cy), Align2::RIGHT_CENTER, local, mono(16.), c);
    }
    if window.open && remaining <= rate.warning_seconds() {
        txt(
            p,
            pos2(x, y + 149.),
            "Charge warning expected. Leave the island now.",
            strong(14.),
            AMBER,
        );
    } else {
        txt(
            p,
            pos2(x, y + 149.),
            "In-game time left",
            regular(14.),
            MUTED,
        );
        txt(
            p,
            pos2(gx, y + 149.),
            &duration(event - game),
            mono(15.),
            MUTED,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::barrier::Sample;

    #[test]
    fn real_server_rollover_is_saved_even_while_the_dialog_is_closed() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::open(dir.path().into()).unwrap();
        let ctx = Context::default();
        let mut panel = Calculator::default();
        panel.open(&mut vault).unwrap();
        // Two consecutive distinct LastUpdated values observed on 6585.
        let first = Sample {
            day: 175,
            at: 1798121371.681,
        };
        let second = Sample {
            day: 176,
            at: 1798121497.274,
        };
        panel.start_at = None;
        panel.feed = Some(Feed::from_samples(&[first, first, second]));
        panel.poll(&ctx, &vault).unwrap();
        drop(panel);
        drop(vault);

        let mut vault = Vault::open(dir.path().into()).unwrap();
        let mut restored = Calculator::default();
        restored.open(&mut vault).unwrap();
        let rate = restored.settings.rate().unwrap();
        assert_eq!(restored.clock.last, Some(second));
        assert!(restored.clock.synchronized(second.at, rate));
        let midnight = (first.at + second.at) / 2.;
        assert_eq!((midnight * 10.).round() / 10., 1798121434.5);
        restored.display_time(midnight, rate);
        assert_eq!(restored.day, "176");
        assert_eq!(restored.hour, "00");
        assert_eq!(restored.minute, "00");
        restored.display_time(second.at, rate);
        assert_eq!(restored.minute, "15");
    }
}
