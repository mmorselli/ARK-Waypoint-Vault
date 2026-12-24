use super::Sample;
use serde::Deserialize;
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const LIST: &str = "https://cdn2.arkdedicated.com/servers/asa/officialserverlist.json";
const REFRESH: Duration = Duration::from_secs(60);
pub const DEFAULT: &str = "6585";
const UNAVAILABLE: &str = "ARK server list unavailable";
type Update = Result<Sample, &'static str>;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    session_name: Option<String>,
    map_name: Option<String>,
    day_time: Option<serde_json::Value>,
    last_updated: Option<u64>,
}

fn server_number(name: &str) -> Option<u32> {
    let name = name.split_whitespace().next()?;
    // Some seasonal servers put their number before "-Dragontopia".
    let id = name.strip_suffix("-Dragontopia").unwrap_or(name);
    id.rsplit(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn lookup(bytes: &[u8], number: u32) -> Update {
    let entries: Vec<Entry> =
        serde_json::from_slice(bytes).map_err(|_| "Invalid ARK server list")?;
    let mut matched = entries.iter().filter(|entry| {
        entry.map_name.as_deref() == Some("Dragontopia_WP")
            && entry.session_name.as_deref().and_then(server_number) == Some(number)
    });
    let server = matched.next().ok_or("Dragontopia server not listed")?;
    if matched.next().is_some() {
        return Err("Multiple servers share this number");
    }
    let day = server
        .day_time
        .as_ref()
        .and_then(|v| {
            if let Some(s) = v.as_str() {
                s.parse::<u32>().ok()
            } else {
                v.as_u64()?.try_into().ok()
            }
        })
        .filter(|&n| n > 0)
        .ok_or("Game day unavailable")?;
    let at = server.last_updated.ok_or("Server timestamp unavailable")? as f64 / 1000.;
    Ok(Sample { day, at })
}

fn download(number: u32) -> Update {
    let response = ureq::get(LIST)
        .timeout(Duration::from_secs(15))
        .call()
        .map_err(|_| UNAVAILABLE)?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(16 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|_| UNAVAILABLE)?;
    let sample = lookup(&bytes, number)?;
    if !sample.fresh(chrono::Utc::now().timestamp_millis() as f64 / 1000.) {
        return Err("Outdated ARK server data");
    }
    Ok(sample)
}

// Each receiver belongs to one server. Dropping it stops the worker and
// prevents a late response from changing the clock after a server switch.
pub struct Feed {
    pub updates: Receiver<Update>,
    _stop: Sender<()>,
}

impl Feed {
    #[cfg(test)]
    pub fn from_samples(samples: &[Sample]) -> Self {
        let (send, updates) = mpsc::channel();
        let (stop, _) = mpsc::channel();
        for &sample in samples {
            send.send(Ok(sample)).unwrap();
        }
        Self {
            updates,
            _stop: stop,
        }
    }

    pub fn start(number: u32, repaint: impl Fn() + Send + 'static) -> Self {
        let (send, updates) = mpsc::channel();
        let (stop, closed) = mpsc::channel();
        std::thread::spawn(move || {
            loop {
                let started = Instant::now();
                if send.send(download(number)).is_err() {
                    break;
                }
                repaint();
                if !matches!(
                    closed.recv_timeout(REFRESH.saturating_sub(started.elapsed())),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
        Self {
            updates,
            _stop: stop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_number_on_dragontopia_only() {
        assert_eq!(
            server_number("ExpiresFeb26-EU-PVE3662-Dragontopia - (v104.13)"),
            Some(3662)
        );
        let data = br#"[
          {"SessionName":"NA-PVP-Dragontopia16585 - (v1)","MapName":"Dragontopia_WP","DayTime":"3"},
          {"SessionName":"EU-PVE-Dragontopia6585 - (v1)","MapName":"Extinction_WP","DayTime":"4"},
          {"SessionName":"EU-PVE-Dragontopia6585 - (v104.13)","MapName":"Dragontopia_WP","DayTime":"175","LastUpdated":1798120642586},
          {"SessionName":"EU-PVE-Modded-Dragontopia200","MapName":"Dragontopia_WP","DayTime":20,"LastUpdated":1000}
        ]"#;
        assert_eq!(
            lookup(data, 6585).unwrap(),
            Sample {
                day: 175,
                at: 1798120642.586
            }
        );
        assert_eq!(lookup(data, 200).unwrap().day, 20);
        assert!(lookup(data, 585).is_err());
        assert!(lookup(data, 16585).is_err());
        assert!(lookup(b"not JSON", 6585).is_err());
    }

    #[test]
    #[ignore = "requires the live official ARK server list"]
    fn live_dragontopia_server() {
        let feed = Feed::start(6585, || {});
        let sample = feed
            .updates
            .recv_timeout(Duration::from_secs(20))
            .unwrap()
            .unwrap();
        let now = chrono::Utc::now().timestamp_millis() as f64 / 1000.;
        println!("{sample:?}, age {:.1} seconds", now - sample.at);
        assert!(sample.fresh(now));
    }
}
