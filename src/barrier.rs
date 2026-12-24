use chrono::{NaiveTime, Timelike};

pub const DEFAULT_DAY: u32 = 10;

pub struct Calculator {
    pub day: String,
    pub time: String,
    pub server: Server,
}

pub struct Server {
    pub period: String,
    pub duration: String,
    pub anchor: String,
    pub minutes_per_day: String,
}

impl Default for Calculator {
    fn default() -> Self {
        Self {
            day: DEFAULT_DAY.to_string(),
            time: "12:00".into(),
            server: Server::default(),
        }
    }
}

impl Default for Server {
    fn default() -> Self {
        Self {
            period: "3".into(),
            duration: "1.75".into(),
            anchor: "4.5".into(),
            minutes_per_day: "60".into(),
        }
    }
}

#[derive(Debug)]
pub struct Status {
    pub open: bool,
    pub days_left: f64,
    pub real_minutes: f64,
    pub event_day: u64,
    pub event_time: String,
}

fn decimal(input: &str) -> Option<f64> {
    input
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|value| value.abs() <= f64::from(u32::MAX))
}

impl Calculator {
    pub fn day_number(&self) -> Option<u32> {
        self.day.trim().parse().ok()
    }

    pub fn status(&self) -> Result<Status, &'static str> {
        let day = self
            .day_number()
            .ok_or("Enter a whole day number starting at 0.")?;
        let time = NaiveTime::parse_from_str(self.time.trim(), "%H:%M")
            .map_err(|_| "Enter a time from 00:00 to 23:59.")?;
        let period = decimal(&self.server.period)
            .filter(|&value| value >= 0.1)
            .ok_or("Cycle length must be at least 0.1 days.")?;
        let duration = decimal(&self.server.duration)
            .filter(|&value| value >= 0.05)
            .ok_or("Open duration must be at least 0.05 days.")?
            .min(period);
        let anchor = decimal(&self.server.anchor)
            .ok_or("Enter an opening day, such as 4.5 for day 4 at noon.")?;
        let minutes_per_day = decimal(&self.server.minutes_per_day)
            .filter(|&value| value >= 1.)
            .ok_or("Enter at least 1 real minute per game day.")?;

        // The reference opening may be later than the entered game time.
        let now = f64::from(day) + f64::from(time.hour()) / 24. + f64::from(time.minute()) / 1440.;
        let phase = (now - anchor).rem_euclid(period);
        let open = phase < duration;
        let days_left = (if open { duration } else { period }) - phase;
        // Round before splitting the date so 23:59:30 rolls over to the next day.
        let event = ((now + days_left) * 1440.).round() as u64;
        Ok(Status {
            open,
            days_left,
            real_minutes: days_left * minutes_per_day,
            event_day: event / 1440,
            event_time: format!("{:02}:{:02}", event / 60 % 24, event % 60),
        })
    }
}

pub fn duration(minutes: f64) -> String {
    let minutes = minutes.round() as u64;
    let days = minutes / 1440;
    let rest = format!("{}h {:02}m", minutes / 60 % 24, minutes % 60);
    if days > 0 {
        format!("{days}d {rest}")
    } else {
        rest
    }
}

pub fn total(value: f64, places: usize, unit: &str) -> String {
    // PHP's number_format rounds halfway values up. Compare in the original
    // units because scaling e.g. 1.275 by 100 can put it just below 127.5.
    let scale = 10_f64.powi(places as i32);
    let lower = (value * scale).floor();
    let rounded = if value >= (lower + 0.5) / scale {
        lower + 1.
    } else {
        lower
    };
    format!("{:.places$} {unit}", rounded / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cycle_includes_opening_but_excludes_closing() {
        let mut calc = Calculator::default();
        let opening = calc.status().unwrap();
        assert!(opening.open);
        assert_eq!(opening.days_left, 1.75);
        assert_eq!(duration(opening.days_left * 1440.), "1d 18h 00m");
        assert_eq!(duration(opening.real_minutes), "1h 45m");
        for (day, time, open, next_day, next_time, left) in [
            ("0", "00:00", true, 0, "06:00", "6h 00m"),
            ("1", "11:59", false, 1, "12:00", "0h 01m"),
            ("4", "12:00", true, 6, "06:00", "1d 18h 00m"),
            ("12", "05:59", true, 12, "06:00", "0h 01m"),
            ("12", "06:00", false, 13, "12:00", "1d 6h 00m"),
            ("13", "11:59", false, 13, "12:00", "0h 01m"),
            ("13", "12:00", true, 15, "06:00", "1d 18h 00m"),
        ] {
            calc.day = day.into();
            calc.time = time.into();
            let status = calc.status().unwrap();
            assert_eq!(status.open, open);
            assert_eq!(
                (status.event_day, status.event_time.as_str()),
                (next_day, next_time)
            );
            assert_eq!(duration(status.days_left * 1440.), left);
        }
    }

    #[test]
    fn server_parameters_accept_decimal_commas_and_round_to_minutes() {
        let mut calc = Calculator {
            day: "11".into(),
            time: "14:30".into(),
            server: Server {
                period: "2,4".into(),
                duration: "1.3".into(),
                anchor: "1,15".into(),
                minutes_per_day: "30,5".into(),
            },
        };
        let status = calc.status().unwrap();
        assert!(status.open);
        assert_eq!(status.event_day, 12);
        assert_eq!(status.event_time, "01:12");
        assert_eq!(duration(status.days_left * 1440.), "10h 42m");
        assert_eq!(duration(status.real_minutes), "0h 14m");

        calc.server.period = "1".into();
        calc.server.anchor = "-0.0001".into();
        let status = calc.status().unwrap();
        assert_eq!(status.event_day, 12, "open duration is capped at one cycle");
        assert_eq!(status.event_time, "00:00");
    }

    #[test]
    fn decimal_totals_round_half_up() {
        assert_eq!(total(0.125, 2, "days"), "0.13 days");
        assert_eq!(total(1.275, 2, "days"), "1.28 days");
        assert_eq!(total(11.25, 1, "min"), "11.3 min");
    }

    #[test]
    fn invalid_inputs_do_not_show_a_prediction() {
        for (day, time) in [
            ("-1", "12:00"),
            ("", "12:00"),
            ("4", "24:00"),
            ("3", "08:60"),
        ] {
            let calc = Calculator {
                day: day.into(),
                time: time.into(),
                ..Default::default()
            };
            assert!(calc.status().is_err());
        }
        let mut calc = Calculator::default();
        calc.server.period = "0".into();
        assert!(calc.status().is_err());
        calc.server.period = "NaN".into();
        assert!(calc.status().is_err());
    }
}
