use crate::{
    backup::{self, Backup, Kind},
    barrier::{Clock, Settings as BarrierSettings, server},
    ini::{Document, GAME_SECTION, MAX_SIZE},
    mark::Mark,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub mod presets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Current,
    Collected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Copy,
    Move,
    Delete,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RestoreMode {
    #[default]
    Merge,
    Overwrite,
}

#[derive(Default, Debug)]
pub struct Report {
    pub added: usize,
    pub duplicates: usize,
    pub removed: usize,
    pub conflicts: usize,
    pub invalid: usize,
    pub backup: Option<PathBuf>,
}

impl Report {
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.added > 0 {
            parts.push(format!("{} added", self.added));
        }
        if self.removed > 0 {
            parts.push(format!("{} removed", self.removed));
        }
        if self.duplicates > 0 {
            parts.push(format!("{} already present", self.duplicates));
        }
        if self.conflicts > 0 {
            parts.push(format!(
                "{} different versions kept at source",
                self.conflicts
            ));
        }
        if self.invalid > 0 {
            parts.push(format!("{} malformed lines skipped", self.invalid));
        }
        if self.backup.is_some() {
            parts.push("INI backup saved".into());
        }
        if parts.is_empty() {
            "No waypoints found".into()
        } else {
            parts.join("  ·  ")
        }
    }
}

pub struct Vault {
    conn: Connection,
    pub root: PathBuf,
    pub path: Option<PathBuf>,
    pub barrier_day: u32,
    pub barrier_server: String,
    pub barrier_settings: BarrierSettings,
    pub doc: Option<Document>,
    pub load_error: Option<String>,
    library: Vec<Mark>,
}

impl Vault {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let conn = Connection::open(root.join("waypoints.sqlite3"))?;
        presets::init(&conn)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS marks(identity BLOB PRIMARY KEY, raw TEXT NOT NULL,
            saved_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);",
        )?;
        let setting = |key: &str| {
            conn.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .optional()
        };
        let path = setting("ini")?;
        let barrier_day = setting("barrier_day")?
            .and_then(|value| value.parse().ok())
            .unwrap_or(10);
        let barrier_server = setting("barrier_server")?.unwrap_or_else(|| server::DEFAULT.into());
        // The old fixed opening day/time has no equivalent in a fractional cycle.
        let barrier_settings = setting("barrier_schedule")?
            .and_then(|value| serde_json::from_str(&value).ok())
            .filter(BarrierSettings::is_valid)
            .unwrap_or_default();
        let mut vault = Self {
            conn,
            root,
            path: path.filter(|s| !s.trim().is_empty()).map(PathBuf::from),
            barrier_day,
            barrier_server,
            barrier_settings,
            doc: None,
            load_error: None,
            library: vec![],
        };
        vault.reload()?;
        Ok(vault)
    }

    pub fn set_barrier_day(&mut self, day: u32) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('barrier_day', ?1)",
            [day],
        )?;
        self.barrier_day = day;
        Ok(())
    }

    pub fn set_barrier_settings(&mut self, settings: &BarrierSettings) -> Result<()> {
        if settings != &self.barrier_settings && settings.is_valid() {
            self.conn.execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES ('barrier_schedule', ?1)",
                [serde_json::to_string(settings)?],
            )?;
            self.barrier_settings.clone_from(settings);
        }
        Ok(())
    }

    pub fn select_barrier_server(&mut self, number: &str) -> Result<Clock> {
        let clock = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key=?1",
                [format!("barrier_clock_{number}")],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if self.barrier_server != number {
            self.conn.execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES ('barrier_server', ?1)",
                [number],
            )?;
            self.barrier_server = number.into();
        }
        Ok(clock)
    }

    pub fn save_barrier_clock(&self, clock: &Clock) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            [
                format!("barrier_clock_{}", self.barrier_server),
                serde_json::to_string(clock)?,
            ],
        )?;
        Ok(())
    }

    pub fn backups(&self) -> PathBuf {
        self.root.join("Backups")
    }

    pub fn game_folder(&self) -> Option<&Path> {
        self.path.as_deref()?.parent()
    }

    pub fn backup_settings(&self) -> Result<Backup> {
        let folder = self
            .game_folder()
            .context("Choose a game file in Settings")?;
        backup::zip_settings(folder, &self.backups())
    }

    pub fn backup_waypoints(&self) -> Result<Backup> {
        let path = self
            .path
            .as_deref()
            .context("Choose a game file in Settings")?;
        let doc = self.doc.as_ref().context("Reload the game file")?;
        doc.unchanged(path)?;
        ensure!(!doc.marks.is_empty(), "No current waypoints to back up");
        backup::create(&self.backups(), Kind::Waypoints, doc.marks.len(), |file| {
            write_waypoints(file, &doc.marks)?;
            ensure!(
                file.metadata()?.len() <= MAX_SIZE,
                "Backup exceeds the 64 MiB limit"
            );
            doc.unchanged(path)
        })
    }

    pub fn restore(&mut self, backup: &Backup, mode: RestoreMode) -> Result<Report> {
        ensure!(backup.kind != Kind::Settings, "Select a waypoint backup");
        let saved = Document::read(&backup.path)?;
        saved.validate_target()?;
        ensure!(
            saved.marks.len() == backup.count
                && (backup.kind == Kind::Automatic || saved.invalid.is_empty()),
            "The backup is incomplete or damaged. Current waypoints are unchanged."
        );
        let backups = self.backups();
        let path = self
            .path
            .as_deref()
            .context("Choose a game file in Settings")?;
        let doc = self.doc.as_mut().context("Reload the game file")?;
        let mut report = Report {
            invalid: saved.invalid.len(),
            ..Default::default()
        };
        let mut add = saved.marks;
        let mut remove = vec![];
        match mode {
            RestoreMode::Merge => {
                let mut keys: HashSet<_> = doc.marks.iter().map(Mark::key).collect();
                add.retain(|m| keys.insert(m.key()));
                report.duplicates = backup.count - add.len();
            }
            RestoreMode::Overwrite => {
                // Preserve the original order and repeated records in an exact restore.
                if doc
                    .marks
                    .iter()
                    .map(|m| &m.raw)
                    .eq(add.iter().map(|m| &m.raw))
                {
                    add.clear();
                    report.duplicates = backup.count;
                } else {
                    remove.extend(0..doc.marks.len());
                }
            }
        }
        report.added = add.len();
        report.removed = remove.len();
        report.backup = doc.save(path, &backups, &remove, &add)?;
        Ok(report)
    }

    pub fn marks(&self, tab: Tab) -> &[Mark] {
        match tab {
            Tab::Current => self.doc.as_ref().map_or(&[], |d| &d.marks),
            Tab::Collected => &self.library,
        }
    }

    pub fn choose(&mut self, path: PathBuf) -> Result<()> {
        let doc = Document::read(&path)?;
        doc.validate_target()?;
        self.conn.execute(
            "INSERT OR REPLACE INTO settings VALUES ('ini',?1)",
            [path.to_string_lossy().as_ref()],
        )?;
        self.path = Some(path);
        self.doc = Some(doc);
        self.load_error = None;
        Ok(())
    }

    pub fn reload(&mut self) -> Result<()> {
        self.reload_library()?;
        let Some(path) = &self.path else {
            self.doc = None;
            self.load_error = None;
            return Ok(());
        };
        match Document::read(path).and_then(|d| {
            d.validate_target()?;
            Ok(d)
        }) {
            Ok(doc) => {
                self.doc = Some(doc);
                self.load_error = None;
            }
            Err(e) => {
                self.doc = None;
                self.load_error = Some(format!("{e:#}"));
            }
        }
        Ok(())
    }

    fn reload_library(&mut self) -> Result<()> {
        let mut stmt = self.conn.prepare("SELECT raw FROM marks ORDER BY rowid")?;
        let mut rows = stmt.query([])?;
        let mut library = vec![];
        while let Some(row) = rows.next()? {
            library.push(Mark::parse(&row.get::<_, String>(0)?)?);
        }
        self.library = library;
        Ok(())
    }

    pub fn import(&mut self, path: &Path) -> Result<Report> {
        let doc = Document::read(path)?;
        let mut report = Report {
            invalid: doc.invalid.len(),
            ..Default::default()
        };
        let tx = self.conn.transaction()?;
        for m in &doc.marks {
            if insert(&tx, m)? {
                report.added += 1;
            } else {
                report.duplicates += 1;
            }
        }
        tx.commit()?;
        self.reload_library()?;
        Ok(report)
    }

    pub fn export(&self, tab: Tab, indices: &[usize], path: &Path) -> Result<()> {
        ensure!(!indices.is_empty(), "Choose at least one waypoint");
        let mut file =
            tempfile::NamedTempFile::new_in(path.parent().context("Missing directory")?)?;
        let marks = indices
            .iter()
            .map(|&i| self.marks(tab).get(i).context("Reload the waypoint list"))
            .collect::<Result<Vec<_>>>()?;
        write_waypoints(file.as_file_mut(), marks)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(path)
            .context("Choose a new filename to avoid overwriting existing files")?;
        Ok(())
    }

    pub fn apply(&mut self, tab: Tab, action: Action, selected: &[usize]) -> Result<Report> {
        let mut report = Report::default();
        ensure!(!selected.is_empty(), "Select at least one waypoint");
        let mut unique = HashSet::new();
        let indices: Vec<_> = selected
            .iter()
            .copied()
            .filter(|i| unique.insert(*i))
            .collect();
        ensure!(
            indices.iter().all(|&i| i < self.marks(tab).len()),
            "Reload the waypoint list"
        );
        let backups = self.backups();
        let mut remove = Vec::new();
        match tab {
            Tab::Current => {
                let path = self
                    .path
                    .clone()
                    .context("Choose a game file in Settings")?;
                let doc = self
                    .doc
                    .as_mut()
                    .context("Choose a game file in Settings")?;
                doc.unchanged(&path)?;
                if action == Action::Delete {
                    remove = indices;
                } else {
                    let tx = self
                        .conn
                        .transaction_with_behavior(TransactionBehavior::Immediate)?;
                    for i in indices {
                        let m = &doc.marks[i];
                        if insert(&tx, m)? {
                            report.added += 1;
                        } else {
                            report.duplicates += 1;
                            if action == Action::Move && !exact_copy(&tx, m)? {
                                report.conflicts += 1;
                                continue;
                            }
                        }
                        if action == Action::Move {
                            remove.push(i);
                        }
                    }
                    // Make the destination durable first. A failed INI write can
                    // leave a second copy, but cannot discard the original.
                    tx.commit()?;
                    self.reload_library()?;
                }
                report.backup = self
                    .doc
                    .as_mut()
                    .unwrap()
                    .save(&path, &backups, &remove, &[])?;
            }
            Tab::Collected => {
                let tx = self
                    .conn
                    .transaction_with_behavior(TransactionBehavior::Immediate)?;
                let mut add = vec![];
                if action == Action::Delete {
                    remove = indices;
                } else {
                    let path = self
                        .path
                        .as_deref()
                        .context("Choose a game file in Settings")?;
                    let doc = self
                        .doc
                        .as_mut()
                        .context("Choose a game file in Settings")?;
                    let mut existing: HashMap<_, _> = doc
                        .marks
                        .iter()
                        .map(|m| (m.key(), m.raw.as_str()))
                        .collect();
                    for i in indices {
                        let m = &self.library[i];
                        ensure!(exact_copy(&tx, m)?, "The collection changed. Reload first.");
                        if let Some(raw) = existing.get(&m.key()) {
                            report.duplicates += 1;
                            if action == Action::Move && *raw != m.raw {
                                report.conflicts += 1;
                                continue;
                            }
                        } else {
                            existing.insert(m.key(), &m.raw);
                            add.push(m.clone());
                            report.added += 1;
                        }
                        if action == Action::Move {
                            remove.push(i);
                        }
                    }
                    report.backup = doc.save(path, &backups, &[], &add)?;
                }
                for &i in &remove {
                    let m = &self.library[i];
                    ensure!(
                        tx.execute(
                            "DELETE FROM marks WHERE identity=? AND raw=?",
                            params![m.key().as_bytes(), m.raw]
                        )? == 1,
                        "The collection changed. Reload first."
                    );
                }
                tx.commit()?;
                self.reload_library()?;
            }
        }
        report.removed = remove.len();
        Ok(report)
    }
}

fn write_waypoints<'a>(
    file: &mut fs::File,
    marks: impl IntoIterator<Item = &'a Mark>,
) -> Result<()> {
    let mut writer = std::io::BufWriter::new(file);
    write!(writer, "{GAME_SECTION}\r\n")?;
    for mark in marks {
        write!(writer, "{}\r\n", mark.raw)?;
    }
    writer.flush()?;
    Ok(())
}

fn insert(conn: &Connection, m: &Mark) -> Result<bool> {
    Ok(conn.execute(
        "INSERT INTO marks(identity,raw) VALUES(?,?) ON CONFLICT(identity) DO NOTHING",
        params![m.key().as_bytes(), m.raw],
    )? == 1)
}

fn exact_copy(conn: &Connection, m: &Mark) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM marks WHERE identity=? AND raw=?)",
        params![m.key().as_bytes(), m.raw],
        |r| r.get(0),
    )?)
}
