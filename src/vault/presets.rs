use super::Vault;
use crate::{
    backup,
    ini::{
        Document,
        graphics::{ENGINE, GAME, Setting, Values},
    },
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub(super) fn init(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys=ON;
         CREATE TABLE IF NOT EXISTS presets(
             id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
             name_lower TEXT UNIQUE NOT NULL, created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
         );
         CREATE TABLE IF NOT EXISTS preset_values(
             preset_id INTEGER NOT NULL REFERENCES presets(id) ON DELETE CASCADE,
             file TEXT NOT NULL, section TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL,
             PRIMARY KEY(preset_id,file,section,key)
         );",
    )?;
    Ok(())
}

pub struct Preset {
    pub id: i64,
    pub name: String,
    pub saved: String,
    pub values: Values,
}

pub struct Graphics {
    game_path: PathBuf,
    engine: Option<Document>,
    pub values: Values,
}

impl Graphics {
    pub fn has_engine(&self) -> bool {
        self.engine.is_some()
    }

    pub fn check_engine(&self) -> Result<()> {
        let path = self.game_path.with_file_name(ENGINE);
        match &self.engine {
            Some(doc) => doc.unchanged(&path).context(ENGINE),
            None => {
                ensure!(
                    !path.try_exists()?,
                    "Engine.ini appeared on disk. Reload first."
                );
                Ok(())
            }
        }
    }

    fn check(&self, vault: &Vault) -> Result<()> {
        ensure!(
            vault.path.as_ref() == Some(&self.game_path),
            "Game file changed. Reload first."
        );
        vault
            .doc
            .as_ref()
            .context("Reload the game file")?
            .unchanged(&self.game_path)?;
        self.check_engine()
    }

    fn write_engine(&self, path: &Path, temp: tempfile::NamedTempFile) -> Result<()> {
        if let Some(engine) = &self.engine {
            engine.replace(path, temp)?;
        } else {
            temp.persist_noclobber(path)
                .context("Could not create Engine.ini")?;
        }
        Ok(())
    }
}

fn name_parts(name: &str) -> Result<(&str, String)> {
    let name = name.trim();
    ensure!(
        !name.is_empty() && !name.chars().any(char::is_control),
        "Enter a preset name."
    );
    Ok((name, name.to_lowercase()))
}

const DUPLICATE: &str = "A preset with this name already exists.";
const STALE: &str = "The preset changed. Reload before continuing.";

impl Vault {
    pub fn graphics(&self) -> Result<Graphics> {
        let game_path = self
            .path
            .clone()
            .context("Choose a game file in Settings")?;
        let game = self.doc.as_ref().context("Reload the game file")?;
        game.unchanged(&game_path)?;
        let engine_path = game_path.with_file_name(ENGINE);
        ensure!(
            game_path
                .file_name()
                .is_some_and(|s| !s.eq_ignore_ascii_case(ENGINE)),
            "Choose GameUserSettings.ini as the game file."
        );
        let mut values = game.graphics(GAME);
        let engine = if engine_path.try_exists()? {
            let engine = Document::read(&engine_path).context(ENGINE)?;
            values.extend(engine.graphics(ENGINE));
            Some(engine)
        } else {
            None
        };
        Ok(Graphics {
            game_path,
            engine,
            values,
        })
    }

    pub fn presets(&self) -> Result<Vec<Preset>> {
        let mut query = self.conn.prepare(
            "SELECT p.id,p.name,strftime('%Y-%m-%d  %H:%M',p.created_at,'localtime'),
                    v.file,v.section,v.key,v.value
             FROM presets p LEFT JOIN preset_values v ON p.id=v.preset_id ORDER BY p.id DESC",
        )?;
        let mut rows = query.query([])?;
        let mut list: Vec<Preset> = vec![];
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            if list.last().is_none_or(|p| p.id != id) {
                list.push(Preset {
                    id,
                    name: row.get(1)?,
                    saved: row.get(2)?,
                    values: Values::new(),
                });
            }
            // A newer app may know settings this build cannot safely apply.
            if let Some(file) = row.get::<_, Option<String>>(3)?
                && let Some(key) =
                    Setting::known(&file, &row.get::<_, String>(4)?, &row.get::<_, String>(5)?)
            {
                let value: String = row.get(6)?;
                if key.accepts(&value) {
                    list.last_mut().unwrap().values.insert(key, value);
                }
            }
        }
        Ok(list)
    }

    pub fn save_preset(&mut self, current: &Graphics, name: &str) -> Result<i64> {
        let (name, lower) = name_parts(name)?;
        current.check(self)?;
        ensure!(
            !current.values.is_empty(),
            "No supported graphics settings found."
        );
        let tx = self.conn.transaction()?;
        ensure!(tx.execute(
            "INSERT INTO presets(name,name_lower) VALUES(?,?) ON CONFLICT(name_lower) DO NOTHING",
            params![name, lower]
        )? == 1, DUPLICATE);
        let id = tx.last_insert_rowid();
        {
            let mut stmt = tx.prepare(
                "INSERT INTO preset_values(preset_id,file,section,key,value) VALUES(?,?,?,?,?)",
            )?;
            for (key, value) in &current.values {
                stmt.execute(params![id, key.file, key.section, key.key, value])?;
            }
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn rename_preset(&self, preset: &Preset, name: &str) -> Result<()> {
        let (name, lower) = name_parts(name)?;
        let updated = self.conn.execute(
            "UPDATE OR IGNORE presets SET name=?,name_lower=? WHERE id=? AND name=?",
            params![name, lower, preset.id, preset.name],
        )?;
        ensure!(
            updated == 1,
            "Name already used or preset changed. Reload and try again."
        );
        Ok(())
    }

    pub fn delete_preset(&self, preset: &Preset) -> Result<()> {
        ensure!(
            self.conn.execute(
                "DELETE FROM presets WHERE id=? AND name=?",
                params![preset.id, preset.name]
            )? == 1,
            STALE
        );
        Ok(())
    }

    pub fn apply_preset(&mut self, current: &Graphics, preset: &Preset) -> Result<()> {
        ensure!(
            self.conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM presets WHERE id=? AND name=?)",
                params![preset.id, preset.name],
                |r| r.get::<_, bool>(0)
            )?,
            STALE
        );
        current.check(self)?;
        let game_path = &current.game_path;
        let engine_path = game_path.with_file_name(ENGINE);
        let game = self.doc.as_ref().context("Reload the game file")?;
        let empty = Document::default();
        let engine = current.engine.as_ref().unwrap_or(&empty);

        // Validate and stage both documents before touching either original.
        let new_game = game.with_graphics(GAME, &preset.values)?;
        let new_engine = engine.with_graphics(ENGINE, &preset.values)?;
        let game_temp = new_game.as_ref().map(|d| d.stage(game_path)).transpose()?;
        let engine_temp = new_engine
            .as_ref()
            .map(|d| d.stage(&engine_path))
            .transpose()?;
        let mut originals = vec![];
        if game_temp.is_some() {
            originals.push(game_path.clone());
        }
        if engine_temp.is_some() && current.has_engine() {
            originals.push(engine_path.clone());
        }
        if !originals.is_empty() {
            backup::zip_files(&originals, &self.backups())?;
        }
        current.check(self)?;
        if let Some(temp) = game_temp {
            game.replace(game_path, temp)?;
        }
        if let Some(temp) = engine_temp
            && let Err(error) = current.write_engine(&engine_path, temp)
        {
            // Roll back only if the first file still matches what we just wrote.
            if let Some(revised) = new_game {
                game.stage(game_path).and_then(|temp| revised.replace(game_path, temp))
                    .with_context(|| format!("Engine.ini failed ({error:#}). Could not roll back the game file. Check the ZIP in Backups."))?;
            }
            return Err(error);
        }
        if let Some(revised) = new_game {
            self.doc = Some(revised);
        }
        Ok(())
    }
}
