use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Datelike, Local, NaiveDateTime, Timelike, Utc};
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const STAMP: &str = "%Y%m%d-%H%M%S%.9fZ";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Waypoints,
    Automatic,
    Settings,
}

impl Kind {
    fn format(self) -> (&'static str, &'static str) {
        match self {
            Self::Waypoints => ("Waypoints", "ini"),
            Self::Automatic => ("GameUserSettings", "ini"),
            Self::Settings => ("GameSettings", "zip"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Backup {
    pub path: PathBuf,
    pub kind: Kind,
    pub created: DateTime<Utc>,
    pub count: usize,
}

impl Backup {
    // Keep history on disk so listing even large backups only needs their filenames.
    fn from_path(path: PathBuf) -> Option<Self> {
        let (prefix, rest) = path.file_stem()?.to_str()?.split_once('-')?;
        let (stamp, count) = rest.rsplit_once('-')?;
        let ext = path.extension()?.to_str()?;
        let kind = [Kind::Waypoints, Kind::Automatic, Kind::Settings]
            .into_iter()
            .find(|k| k.format() == (prefix, ext))?;
        Some(Self {
            kind,
            created: NaiveDateTime::parse_from_str(stamp, STAMP).ok()?.and_utc(),
            count: count.parse().ok()?,
            path,
        })
    }

    pub fn local_time(&self) -> String {
        self.created
            .with_timezone(&Local)
            .format("%Y-%m-%d  %H:%M:%S%.3f")
            .to_string()
    }
}

pub fn history(dir: &Path) -> Result<Vec<Backup>> {
    let files = match fs::read_dir(dir) {
        Ok(files) => files,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut history = vec![];
    for file in files {
        let file = file?;
        if file.file_type()?.is_file()
            && let Some(backup) = Backup::from_path(file.path())
        {
            history.push(backup);
        }
    }
    history.sort_unstable_by_key(|b| std::cmp::Reverse(b.created));
    Ok(history)
}

pub fn create(
    dir: &Path,
    kind: Kind,
    count: usize,
    write: impl FnOnce(&mut File) -> Result<()>,
) -> Result<Backup> {
    fs::create_dir_all(dir)?;
    let mut temp = NamedTempFile::new_in(dir)?;
    write(temp.as_file_mut())?;
    temp.as_file().sync_all()?;
    let (prefix, ext) = kind.format();
    let mut created = Utc::now();
    loop {
        let path = dir.join(format!("{prefix}-{}-{count}.{ext}", created.format(STAMP)));
        match temp.persist_noclobber(&path) {
            Ok(_) => {
                return Ok(Backup {
                    path,
                    kind,
                    created,
                    count,
                });
            }
            Err(e) if e.error.kind() == ErrorKind::AlreadyExists => {
                temp = e.file;
                created += chrono::Duration::nanoseconds(1);
            }
            Err(e) => return Err(e).context("Could not save the backup"),
        }
    }
}

pub fn zip_settings(folder: &Path, backups: &Path) -> Result<Backup> {
    let mut files = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ini"))
        {
            files.push(path);
        }
    }
    ensure!(
        !files.is_empty(),
        "No INI files found in {}",
        folder.display()
    );
    files.sort();
    zip_files(&files, backups)
}

pub fn zip_files(files: &[PathBuf], backups: &Path) -> Result<Backup> {
    create(backups, Kind::Settings, files.len(), |file| {
        let mut zip = ZipWriter::new(file);
        for path in files {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .context("Invalid INI filename")?;
            let mut input = File::open(path).with_context(|| format!("Cannot open {name}"))?;
            let metadata = input.metadata()?;
            let modified: DateTime<Local> = metadata.modified()?.into();
            let time = zip::DateTime::from_date_and_time(
                modified.year() as u16,
                modified.month() as u8,
                modified.day() as u8,
                modified.hour() as u8,
                modified.minute() as u8,
                modified.second() as u8,
            )
            .unwrap_or_default();
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .last_modified_time(time)
                .large_file(metadata.len() >= u32::MAX as u64);
            zip.start_file(name, options)?;
            let bytes = io::copy(&mut input, &mut zip)?;
            ensure!(
                bytes == metadata.len() && input.metadata()?.modified()? == metadata.modified()?,
                "{name} changed while creating the archive. Try again."
            );
        }
        zip.finish()?;
        Ok(())
    })
}
