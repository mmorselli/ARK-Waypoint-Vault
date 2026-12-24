pub mod server;

use serde::{Deserialize, Serialize};

// Game time is measured in seconds from midnight at the start of day 1.
// Real time is measured in Unix seconds, including the fractional part.
const DAY: f64 = 86_400.;
const DAWN: f64 = 5.25 * 3600.;
const DUSK: f64 = 20.4 * 3600.;
const DAYLIGHT: f64 = DUSK - DAWN;
const NIGHT: f64 = DAY - DAYLIGHT;
const MAX_SAMPLE_GAP: f64 = 300.;
// Effective duration on the official servers: 1.5 base days × 1.66.
// The duration and cycle frequency are independently adjustable.
pub const DEFAULT_OPEN_DAYS: &str = "2.49";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub base: String,
    pub multiplier: String,
    pub open_days: String,
    pub start: String,
    pub day_minutes: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            base: "5".into(),
            multiplier: "1.66".into(),
            open_days: DEFAULT_OPEN_DAYS.into(),
            start: "1".into(),
            day_minutes: "107.1".into(),
        }
    }
}

fn number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > 0.)
}

impl Settings {
    pub fn rate(&self) -> Result<Rate, &'static str> {
        number(&self.day_minutes)
            .filter(|m| (1.0..=1440.).contains(m))
            .map(|m| Rate(m * 60.))
            .ok_or("Enter 1 to 1440 real minutes per game day.")
    }

    pub fn schedule(&self) -> Result<Schedule, &'static str> {
        let base = number(&self.base).ok_or("Enter a positive base interval.")?;
        let multiplier =
            number(&self.multiplier).ok_or("Enter a positive frequency multiplier.")?;
        let open = number(&self.open_days).ok_or("Enter a positive opening duration.")?;
        let start = self
            .start
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or("The first cycle must start on day 1 or later.")?;
        let period = base / multiplier;
        if !(1. / DAY..=10_000.).contains(&period) || open >= period || open * DAY < 1. {
            return Err("The opening must be shorter than the full cycle.");
        }
        Ok(Schedule {
            origin: midnight(start),
            period: period * DAY,
            duration: open * DAY,
        })
    }

    pub fn is_valid(&self) -> bool {
        self.schedule().is_ok() && self.rate().is_ok()
    }
}

fn midnight(day: u32) -> f64 {
    (f64::from(day) - 1.) * DAY
}

pub fn split_time(game: f64) -> (u32, u32) {
    (
        (game.div_euclid(DAY) + 1.) as u32,
        game.rem_euclid(DAY) as u32,
    )
}

pub struct Schedule {
    origin: f64,
    period: f64,
    duration: f64,
}

pub struct Window {
    pub start: f64,
    pub end: f64,
    pub open: bool,
}

impl Schedule {
    pub fn period_days(&self) -> f64 {
        self.period / DAY
    }

    pub fn window(&self, game: f64) -> Window {
        // Keep the fractional cycle all the way through. Rounding to 3 days
        // here would lose almost 17 in-game hours by day 175.
        let cycle = ((game - self.origin) / self.period).floor();
        let mut end = self.origin + (cycle + 1.) * self.period;
        if end <= game {
            end += self.period;
        }
        let start = end - self.duration;
        Window {
            start,
            end,
            open: game >= start,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate(f64);

impl Rate {
    // Daylight takes 2/3 of the real day. The rest is split across midnight.
    fn real(self, game: f64) -> f64 {
        let t = game.rem_euclid(DAY);
        let light = (t - DAWN).clamp(0., DAYLIGHT);
        self.0 * (game.div_euclid(DAY) + ((t - light) / NIGHT + 2. * light / DAYLIGHT) / 3.)
    }

    fn game(self, real: f64) -> f64 {
        let t = real.rem_euclid(self.0) / self.0 * 3.;
        let light = (t - DAWN / NIGHT).clamp(0., 2.);
        real.div_euclid(self.0) * DAY + (t - light) * NIGHT + light * DAYLIGHT / 2.
    }

    pub fn seconds_until(self, game: f64, event: f64) -> f64 {
        self.real(event) - self.real(game)
    }

    pub fn warning_seconds(self) -> f64 {
        // The HUD gives one server minute of warning on a nominal 90-minute day.
        self.0 / 90.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub day: u32,
    pub at: f64,
}

impl Sample {
    pub fn fresh(self, now: f64) -> bool {
        (-30.0..=MAX_SAMPLE_GAP).contains(&(now - self.at))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Anchor {
    game: f64,
    at: f64,
    synced: bool,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Clock {
    pub last: Option<Sample>,
    anchor: Option<Anchor>,
}

impl Clock {
    pub fn time(&self, now: f64, rate: Rate) -> Option<f64> {
        let a = self.anchor?;
        let elapsed = now - a.at;
        // A clock correction on the PC must not wind the game back by days.
        if elapsed < -30. {
            return None;
        }
        Some(rate.game(rate.real(a.game) + elapsed.max(0.)))
    }

    pub fn set(&mut self, day: u32, hour: u32, minute: u32, now: f64) {
        self.anchor = Some(Anchor {
            game: midnight(day) + f64::from(hour * 3600 + minute * 60),
            at: now,
            synced: false,
        });
    }

    pub fn synchronized(&self, now: f64, rate: Rate) -> bool {
        self.anchor
            .is_some_and(|a| a.synced && now - a.at < rate.0 + MAX_SAMPLE_GAP)
            && self.last.is_some_and(|s| s.fresh(now))
    }

    pub fn observe(&mut self, sample: Sample, rate: Rate) {
        if let Some(last) = self.last {
            let gap = sample.at - last.at;
            if gap <= 0. {
                return;
            }
            if last.day.checked_add(1) == Some(sample.day) && gap <= MAX_SAMPLE_GAP {
                self.anchor = Some(Anchor {
                    game: midnight(sample.day),
                    at: last.at + gap / 2.,
                    synced: true,
                });
            } else if (gap > MAX_SAMPLE_GAP || last.day != sample.day)
                && let Some(anchor) = &mut self.anchor
            {
                anchor.synced = false;
            }
        }
        // A long gap, a restart or a wipe is not a measured midnight. Keep a
        // plausible estimate, but don't carry a wrong day into the new server data.
        if let Some(anchor) = self.anchor
            && sample.at >= anchor.at
            && let Some(game) = self.time(sample.at, rate)
        {
            let diff = rate.seconds_until(midnight(sample.day), game);
            if !(-MAX_SAMPLE_GAP..=rate.0 + MAX_SAMPLE_GAP).contains(&diff) {
                self.anchor = None;
            } else if !(0.0..rate.0).contains(&diff) {
                // The estimate and the latest server day disagree close to midnight.
                self.anchor = Some(Anchor {
                    synced: false,
                    ..anchor
                });
            }
        }
        self.last = Some(sample);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 0.00001, "{a} vs {b}");
    }

    #[test]
    fn dragontopia_observation_and_next_window() {
        let schedule = Settings::default().schedule().unwrap();
        let before = schedule.window(midnight(175) + 16. * 3600. + 46. * 60.);
        assert!(before.open);
        assert_eq!(
            split_time(before.end.round()),
            (175, 16 * 3600 + 46 * 60 + 16)
        );
        let after = schedule.window(midnight(175) + 16. * 3600. + 50. * 60.);
        assert!(!after.open);
        assert_eq!(
            split_time(after.start.round()),
            (176, 5 * 3600 + 18 * 60 + 1)
        );
        assert_eq!(
            split_time(after.end.round()),
            (178, 17 * 3600 + 3 * 60 + 37)
        );
        near(after.end - after.start, 1.5 * 1.66 * DAY);
        near(after.end - before.end, 250. / 83. * DAY);
    }

    #[test]
    fn server_6585_is_open_at_both_day_176_clock_readings() {
        let settings = Settings::default();
        let schedule = settings.schedule().unwrap();
        let rate = settings.rate().unwrap();
        for minute in [2, 25] {
            let mut clock = Clock::default();
            clock.set(176, 18, minute, 1000.);
            let game = clock.time(1000., rate).unwrap();
            let window = schedule.window(game);
            assert!(window.open);
            assert_eq!(
                split_time(window.end.round()),
                (178, 17 * 3600 + 3 * 60 + 37)
            );
            assert!(rate.seconds_until(game, window.end) > 3. * 3600.);
        }
        let custom = Settings {
            open_days: "1.5".into(),
            ..settings
        }
        .schedule()
        .unwrap();
        let game = midnight(176) + 18. * 3600.;
        assert!(!custom.window(game).open);
        near(custom.window(game).end, schedule.window(game).end);
    }

    #[test]
    fn start_is_inclusive_and_end_is_exclusive_across_cycles() {
        for multiplier in ["1.66", "1,66", "1", "2"] {
            let schedule = Settings {
                multiplier: multiplier.into(),
                start: "23".into(),
                ..Default::default()
            }
            .schedule()
            .unwrap();
            for index in -6..100 {
                let w = schedule.window(midnight(23) + (index as f64 + 0.5) * schedule.period);
                assert!(!schedule.window(w.start - 0.01).open);
                assert!(schedule.window(w.start).open);
                assert!(schedule.window(w.end - 0.01).open);
                let next = schedule.window(w.end);
                assert!(!next.open);
                near(next.end, w.end + schedule.period);
            }
        }
    }

    #[test]
    fn time_conversion_crosses_dawn_dusk_and_midnight() {
        let rate = Settings::default().rate().unwrap();
        near(rate.seconds_until(DAWN, DUSK), 4284.);
        near(rate.seconds_until(DUSK, DAY + DAWN), 2142.);
        for day in [-1., 0., 175., 5000.] {
            for at in [0., DAWN - 1., DAWN, DUSK, DUSK + 1., DAY - 1.] {
                let game = DAY * day + at;
                near(rate.game(rate.real(game)), game);
                near(rate.seconds_until(game, game + DAY), 6426.);
            }
        }
        let mut clock = Clock::default();
        clock.set(175, 16, 50, 1000.);
        let game = clock.time(1000., rate).unwrap();
        let window = Settings::default().schedule().unwrap().window(game);
        let until = rate.seconds_until(game, window.start);
        near(clock.time(1000. + until, rate).unwrap(), window.start);
        near(
            rate.seconds_until(clock.time(1005., rate).unwrap(), window.start),
            until - 5.,
        );
    }

    #[test]
    fn sync_uses_midpoint_of_ark_timestamps_and_manual_edits_override_it() {
        let rate = Settings::default().rate().unwrap();
        let mut clock = Clock::default();
        let before = Sample {
            day: 175,
            at: 1000.,
        };
        clock.observe(before, rate);
        assert!(clock.time(1000., rate).is_none());
        clock.set(175, 23, 30, 1010.);
        clock.observe(before, rate);
        assert!(!clock.synchronized(1100., rate));
        clock.observe(
            Sample {
                day: 176,
                at: 1120.,
            },
            rate,
        );
        assert!(clock.synchronized(1190., rate));
        near(clock.time(1060., rate).unwrap(), midnight(176));
        near(
            clock.time(1190., rate).unwrap(),
            midnight(176) + 130. * NIGHT * 3. / rate.0,
        );
        let snapshot = clock;
        clock.observe(before, rate);
        assert_eq!(clock, snapshot);
        assert!(!clock.synchronized(1500., rate));
        clock.set(176, 1, 23, 1190.);
        assert!(!clock.synchronized(1190., rate));
        near(clock.time(1190., rate).unwrap(), midnight(176) + 4980.);
    }

    #[test]
    fn skipped_days_wipes_and_late_samples_do_not_create_a_sync() {
        let rate = Settings::default().rate().unwrap();
        for (day, at) in [(176, 1700.), (177, 1100.), (1, 1100.)] {
            let mut clock = Clock::default();
            clock.set(175, 12, 0, 1000.);
            clock.observe(
                Sample {
                    day: 175,
                    at: 1000.,
                },
                rate,
            );
            clock.observe(Sample { day, at }, rate);
            assert!(!clock.synchronized(at, rate));
            assert!(clock.time(at, rate).is_none());
            assert_eq!(clock.last.unwrap().day, day);
        }
        assert!(!Sample { day: 1, at: 0. }.fresh(400.));
        assert!(!Sample { day: 1, at: 700. }.fresh(400.));
    }

    #[test]
    fn invalid_or_incomplete_parameters_are_rejected() {
        for value in ["", "0", "-1", "nan", "inf", "1e-300", "4"] {
            let s = Settings {
                multiplier: value.into(),
                ..Default::default()
            };
            assert!(!s.is_valid());
        }
        assert!(
            !Settings {
                start: "0".into(),
                ..Default::default()
            }
            .is_valid()
        );
        assert!(
            !Settings {
                day_minutes: "-2".into(),
                ..Default::default()
            }
            .is_valid()
        );
    }
}
