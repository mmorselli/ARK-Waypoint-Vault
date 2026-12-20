use crate::mark::{Mark, is_mark};
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::{Builder, NamedTempFile};

pub const GAME_SECTION: &str = "[/Script/ShooterGame.ShooterGameUserSettings]";
const MAX_SIZE: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Default)]
enum Encoding {
    #[default]
    Utf8,
    Bom,
    Utf16(bool),
}

impl Encoding {
    fn decode(b: &[u8]) -> Result<(Self, String)> {
        let le = b.starts_with(&[255, 254]);
        if le || b.starts_with(&[254, 255]) {
            ensure!(b.len().is_multiple_of(2), "Truncated UTF-16 file");
            let units: Vec<_> = b[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| {
                    let v = [p[0], p[1]];
                    if le {
                        u16::from_le_bytes(v)
                    } else {
                        u16::from_be_bytes(v)
                    }
                })
                .collect();
            Ok((Self::Utf16(le), String::from_utf16(&units)?))
        } else {
            let text = std::str::from_utf8(b)
                .context("Expected UTF-8 or UTF-16 with a byte order mark")?;
            Ok(if let Some(t) = text.strip_prefix('\u{feff}') {
                (Self::Bom, t.to_owned())
            } else {
                (Self::Utf8, text.to_owned())
            })
        }
    }

    fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::Bom => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
            Self::Utf16(le) => std::iter::once(0xfeff)
                .chain(text.encode_utf16())
                .flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() })
                .collect(),
        }
    }
}

#[derive(Default)]
pub struct Document {
    bytes: Vec<u8>,
    encoding: Encoding,
    lines: Vec<String>,
    mark_lines: Vec<usize>,
    pub marks: Vec<Mark>,
    pub invalid: Vec<usize>,
}

impl Document {
    pub fn read(path: &Path) -> Result<Self> {
        let size = fs::metadata(path)
            .with_context(|| format!("Cannot open {}", path.display()))?
            .len();
        ensure!(size <= MAX_SIZE, "File exceeds the 64 MiB limit");
        Self::parse(fs::read(path)?)
    }

    fn parse(bytes: Vec<u8>) -> Result<Self> {
        ensure!(
            bytes.len() as u64 <= MAX_SIZE,
            "File exceeds the 64 MiB limit"
        );
        let (encoding, text) = Encoding::decode(&bytes)?;
        ensure!(!text.contains('\0'), "This file appears to be binary");
        let mut doc = Self {
            bytes,
            encoding,
            lines: text.split_inclusive('\n').map(String::from).collect(),
            ..Self::default()
        };
        for (i, line) in doc.lines.iter().enumerate() {
            if is_mark(line) {
                match Mark::parse(line.trim_end_matches(['\n', '\r'])) {
                    Ok(m) => {
                        doc.marks.push(m);
                        doc.mark_lines.push(i);
                    }
                    Err(_) => doc.invalid.push(i + 1),
                }
            }
        }
        Ok(doc)
    }

    pub fn validate_target(&self) -> Result<()> {
        ensure!(
            !self.marks.is_empty()
                || self
                    .lines
                    .iter()
                    .any(|s| s.trim().eq_ignore_ascii_case(GAME_SECTION))
                || self.lines.iter().all(|l| l.trim().is_empty()),
            "No usable waypoints or ARK settings section found. Choose an ARK configuration file."
        );
        Ok(())
    }

    pub fn unchanged(&self, path: &Path) -> Result<()> {
        ensure!(
            fs::metadata(path)
                .context("Cannot access the current game file")?
                .len()
                == self.bytes.len() as u64
                && fs::read(path).context("Cannot verify the current game file")? == self.bytes,
            "The INI changed on disk. Reload it before continuing."
        );
        Ok(())
    }

    fn rewrite(&self, remove: &[usize], add: &[Mark]) -> Result<Self> {
        let removed = remove
            .iter()
            .map(|&i| {
                self.mark_lines
                    .get(i)
                    .copied()
                    .context("Reload the waypoint list")
            })
            .collect::<Result<HashSet<_>>>()?;
        let eol = if self
            .lines
            .iter()
            .find(|s| s.ends_with('\n'))
            .is_some_and(|s| !s.ends_with("\r\n"))
        {
            "\n"
        } else {
            "\r\n"
        };
        let section = self
            .lines
            .iter()
            .position(|s| s.trim().eq_ignore_ascii_case(GAME_SECTION));
        let end = section
            .map(|start| {
                (start + 1..self.lines.len())
                    .find(|&i| self.lines[i].trim_start().starts_with('['))
                    .unwrap_or(self.lines.len())
            })
            .unwrap_or(self.lines.len());
        let insert = self
            .mark_lines
            .iter()
            .rev()
            .find(|&&i| i < end && section.is_none_or(|s| i > s))
            .map_or(end, |i| i + 1);
        let mut out = String::new();
        for i in 0..=self.lines.len() {
            if i == insert && !add.is_empty() {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push_str(eol);
                }
                if section.is_none() && self.marks.is_empty() {
                    out.push_str(GAME_SECTION);
                    out.push_str(eol);
                }
                for mark in add {
                    out.push_str(&mark.raw);
                    out.push_str(eol);
                }
            }
            if i < self.lines.len() && !removed.contains(&i) {
                out.push_str(&self.lines[i]);
            }
        }
        let result = Self::parse(self.encoding.encode(&out))?;
        ensure!(
            result.marks.len() == self.marks.len() - removed.len() + add.len()
                && result.invalid.len() == self.invalid.len(),
            "Waypoint validation failed. Original file preserved."
        );
        Ok(result)
    }

    pub fn save(
        &mut self,
        path: &Path,
        backups: &Path,
        remove: &[usize],
        add: &[Mark],
    ) -> Result<Option<PathBuf>> {
        self.unchanged(path)?;
        if remove.is_empty() && add.is_empty() {
            return Ok(None);
        }
        ensure!(
            !fs::symlink_metadata(path)?.file_type().is_symlink(),
            "Choose the original file instead of a symbolic link."
        );
        ensure!(
            !fs::metadata(path)?.permissions().readonly(),
            "The game file is read-only."
        );
        let updated = self.rewrite(remove, add)?;
        let mut temp = NamedTempFile::new_in(path.parent().context("Missing INI folder")?)?;
        temp.write_all(&updated.bytes)?;
        temp.as_file().sync_all()?;

        fs::create_dir_all(backups)?;
        let prefix = chrono::Local::now()
            .format("GameUserSettings-%Y%m%d-%H%M%S-")
            .to_string();
        let mut backup = Builder::new()
            .prefix(&prefix)
            .suffix(".ini")
            .tempfile_in(backups)?;
        backup.write_all(&self.bytes)?;
        backup.as_file().sync_all()?;
        let (_, backup_path) = backup.keep().context("Could not keep a backup")?;
        self.unchanged(path)?;
        temp.persist(path)
            .context("Could not replace the INI. Close ARK and check write permissions.")?;
        *self = updated;
        Ok(Some(backup_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: &str = "SavedMinimapMarks=(Name=\"Ice\",Location=(X=1,Y=2,Z=3),MapName=\"Moon_WP\")";

    #[test]
    fn only_selected_lines_change_in_every_encoding() {
        for enc in [
            Encoding::Utf8,
            Encoding::Bom,
            Encoding::Utf16(true),
            Encoding::Utf16(false),
        ] {
            let orig = format!(
                "[Custom Cosmetics]\r\n{W}\r\n; keep è\n{GAME_SECTION}\r\nSavedMinimapMarks=broken\r\n{W}\r\n[Other]\nX=1"
            );
            let d = Document::parse(enc.encode(&orig)).unwrap();
            assert_eq!(d.marks.len(), 2);
            assert_eq!(d.invalid, [5]);
            let alt = W.replace("Ice", "Lava");
            let new = d.rewrite(&[0], &[Mark::parse(&alt).unwrap()]).unwrap();
            let expected = format!(
                "[Custom Cosmetics]\r\n; keep è\n{GAME_SECTION}\r\nSavedMinimapMarks=broken\r\n{W}\r\n{alt}\r\n[Other]\nX=1"
            );
            assert_eq!(new.bytes, enc.encode(&expected));
        }
    }

    #[test]
    fn inserts_into_empty_game_section_or_blank_file() {
        for s in ["", GAME_SECTION, &format!("{GAME_SECTION}\n[Other]\n")] {
            let d = Document::parse(s.as_bytes().to_vec()).unwrap();
            let n = d.rewrite(&[], &[Mark::parse(W).unwrap()]).unwrap();
            assert_eq!(n.lines[1].trim(), W);
            assert_eq!(n.lines[0].trim(), GAME_SECTION);
        }
    }
}
