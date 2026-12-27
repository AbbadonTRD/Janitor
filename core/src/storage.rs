//! The saved list, icons and settings in one SQLite file.

use crate::model::{Program, ProgramId};
use crate::run::Run;
use crate::Error;
use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FILE: &str = "janitor.db";
const VERSION: i64 = 2;
const TABLES: &str = "
    CREATE TABLE IF NOT EXISTS programs (id TEXT PRIMARY KEY, data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS icons (id TEXT PRIMARY KEY, source TEXT NOT NULL, png BLOB NOT NULL, plate TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS runs (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
    PRAGMA user_version = 2;";

/// What the app found when it opened its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    New,
    Existing,
    /// The file was damaged and now lies next to the new one.
    Replaced,
    /// Written by a newer version. Nothing gets saved.
    NewerVersion,
    /// Another program holds the file. Nothing gets saved.
    Locked,
}

/// Background that keeps a single-coloured icon visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Plate {
    None,
    /// The icon is white.
    White,
    /// The icon is black.
    Black,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    pub png: Vec<u8>,
    pub plate: Plate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Brightness {
    Auto,
    Light,
    Dark,
}

/// How the columns of the list stand, except for the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Position in pixels of the screen, size without scaling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Panes {
    pub left: u32,
    pub right: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    Name,
    Version,
    Size,
    Installed,
    Removal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sort {
    pub field: Field,
    pub ascending: bool,
}

/// Who explains unclear leftovers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiService {
    /// Runs on this PC.
    Ollama,
    Claude,
    ChatGpt,
}

/// The own AI of the person. Its key lies in Windows, never here, so nothing else gets in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiChoice {
    pub service: AiService,
    /// `None` takes the usual one.
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `None` follows Windows.
    pub language: Option<String>,
    pub brightness: Brightness,
    pub color: String,
    pub custom_color: String,
    pub window: Option<WindowState>,
    pub panes: Panes,
    /// Version, size, installed, on removal. The name takes the rest.
    pub columns: Vec<u32>,
    pub align: Align,
    pub sort: Sort,
    /// Package ids whose updates the person does not want.
    pub off_updates: Vec<String>,
    /// Days, `None` keeps them for good.
    pub keep_backups: Option<u32>,
    /// The introduction was finished or skipped.
    pub intro_seen: bool,
    /// The explanation on the page with the apps is still open.
    pub install_help: bool,
    /// `None`: off.
    pub ai: Option<AiChoice>,
    /// Package managers that somebody switched on or off. All others are as Janitor thinks best.
    pub managers: BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            brightness: Brightness::Auto,
            color: "night".into(),
            custom_color: "#d2478f".into(),
            window: None,
            panes: Panes { left: 196, right: 320 },
            columns: vec![96, 72, 82, 136],
            align: Align::Left,
            sort: Sort { field: Field::Size, ascending: false },
            off_updates: vec![],
            keep_backups: Some(30),
            intro_seen: false,
            install_help: true,
            ai: None,
            managers: BTreeMap::new(),
        }
    }
}

pub(crate) const LANGUAGES: [&str; 4] = ["de", "en", "fr", "it"];
/// Those with a switch. winget has none, Janitor does not work without it.
pub const MANAGERS: [&str; 15] = [
    "store", "scoop", "choco", "npm", "pnpm", "bun", "pip", "uv", "dotnet", "cargo", "powershell", "vcpkg", "brew", "snap", "apt",
];
const COLORS: [&str; 10] =
    ["night", "green", "indigo", "blue", "teal", "amber", "coral", "magenta", "graphite", "custom"];

impl Settings {
    fn apply(&mut self, key: &str, value: &Value) -> Result<(), Error> {
        fn read<T: DeserializeOwned>(value: &Value, valid: impl Fn(&T) -> bool) -> Result<T, Error> {
            let read = T::deserialize(value)?;
            valid(&read).then_some(read).ok_or_else(|| Error::Setting(value.to_string()))
        }
        let is_hex = |c: &String| {
            c.len() == 7 && c.starts_with('#') && c.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
        };
        let is_model = |m: &str| !m.trim().is_empty() && m.len() <= 200 && !m.contains(char::is_control);
        let width = 40..=4000;
        match key {
            "language" => {
                self.language =
                    read(value, |l: &Option<String>| l.as_ref().is_none_or(|l| LANGUAGES.contains(&l.as_str())))?;
            }
            "brightness" => self.brightness = read(value, |_| true)?,
            "color" => self.color = read(value, |c: &String| COLORS.contains(&c.as_str()))?,
            "customColor" => self.custom_color = read(value, is_hex)?,
            "window" => self.window = read(value, |_| true)?,
            "panes" => {
                self.panes = read(value, |p: &Panes| width.contains(&p.left) && width.contains(&p.right))?;
            }
            "columns" => {
                self.columns = read(value, |c: &Vec<u32>| c.len() == 4 && c.iter().all(|w| width.contains(w)))?;
            }
            "align" => self.align = read(value, |_| true)?,
            "sort" => self.sort = read(value, |_| true)?,
            "offUpdates" => self.off_updates = read(value, |ids: &Vec<String>| ids.len() <= 1000)?,
            "introSeen" => self.intro_seen = read(value, |_: &bool| true)?,
            "installHelp" => self.install_help = read(value, |_: &bool| true)?,
            "ai" => {
                self.ai = read(value, |a: &Option<AiChoice>| {
                    a.as_ref().and_then(|a| a.model.as_deref()).is_none_or(is_model)
                })?;
            }
            "managers" => {
                self.managers = read(value, |m: &BTreeMap<String, bool>| m.keys().all(|k| MANAGERS.contains(&k.as_str())))?;
            }
            "keepBackups" => {
                self.keep_backups = read(value, |d: &Option<u32>| matches!(d, None | Some(30 | 90)))?;
            }
            _ => return Err(Error::Setting(key.into())),
        }
        Ok(())
    }
}

pub struct Storage {
    db: Connection,
}

impl Storage {
    /// Whether anything was ever saved here. `open` would create it.
    pub fn exists(folder: &Path) -> bool {
        folder.join(FILE).is_file()
    }

    /// Never fails. In the worst case the data only lives until the app closes.
    pub fn open(folder: &Path) -> (Storage, Origin) {
        let file = folder.join(FILE);
        let opened = open_file(folder, &file).or_else(|problem| {
            if !(problem.is_damage() && put_aside(folder)) {
                return Err(problem);
            }
            open_file(folder, &file).map(|(db, _)| (db, Origin::Replaced))
        });
        let (db, origin) = opened.unwrap_or_else(|_| (in_memory(), Origin::Locked));
        (Storage { db }, origin)
    }

    pub fn programs(&self) -> Vec<Program> {
        self.rows("SELECT data FROM programs ORDER BY rowid", |row| row.get::<_, String>(0))
            .into_iter()
            .filter_map(|data| serde_json::from_str(&data).ok())
            .collect()
    }

    pub fn set_programs(&mut self, list: &[Program]) -> Result<(), Error> {
        let transaction = self.db.transaction()?;
        transaction.execute("DELETE FROM programs", [])?;
        {
            let mut insert = transaction.prepare("INSERT INTO programs VALUES (?1, ?2)")?;
            for program in list {
                insert.execute(params![program.id.to_string(), serde_json::to_string(program)?])?;
            }
        }
        transaction.execute("DELETE FROM icons WHERE id NOT IN (SELECT id FROM programs)", [])?;
        Ok(transaction.commit()?)
    }

    /// Saves one known program and leaves the others alone.
    pub fn set_program(&self, program: &Program) -> Result<(), Error> {
        self.db.execute(
            "UPDATE programs SET data = ?2 WHERE id = ?1",
            params![program.id.to_string(), serde_json::to_string(program)?],
        )?;
        Ok(())
    }

    /// Source and plate of every saved icon, without the pictures.
    pub fn icon_state(&self) -> Vec<(ProgramId, String, Plate)> {
        self.rows("SELECT id, source, plate FROM icons ORDER BY rowid", |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?, row.get::<_, String>(2)?))
        })
        .into_iter()
        .filter_map(|(id, source, plate)| Some((id.parse().ok()?, source, serde_json::from_str(&plate).ok()?)))
        .collect()
    }

    pub fn icon(&self, id: &ProgramId) -> Option<Icon> {
        let (png, plate) = self
            .db
            .query_row("SELECT png, plate FROM icons WHERE id = ?1", [id.to_string()], |row| {
                Ok((row.get(0)?, row.get::<_, String>(1)?))
            })
            .optional()
            .ok()??;
        Some(Icon { png, plate: serde_json::from_str(&plate).ok()? })
    }

    pub fn set_icon(&self, id: &ProgramId, source: &str, icon: &Icon) -> Result<(), Error> {
        self.db.execute(
            "INSERT OR REPLACE INTO icons VALUES (?1, ?2, ?3, ?4)",
            params![id.to_string(), source, icon.png, serde_json::to_string(&icon.plate)?],
        )?;
        Ok(())
    }

    pub fn save_run(&self, run: &Run) -> Result<(), Error> {
        self.db
            .execute("INSERT OR REPLACE INTO runs VALUES (?1, ?2)", params![run.id, serde_json::to_string(run)?])?;
        Ok(())
    }

    /// All runs, the newest first.
    pub fn runs(&self) -> Vec<Run> {
        self.rows("SELECT data FROM runs ORDER BY id DESC", |row| row.get::<_, String>(0))
            .into_iter()
            .filter_map(|data| serde_json::from_str(&data).ok())
            .collect()
    }

    /// A broken value falls back to its default, the others stay.
    pub fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        for (key, value) in self.rows("SELECT key, value FROM settings", |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        }) {
            if let Ok(value) = serde_json::from_str(&value) {
                let _ = settings.apply(&key, &value);
            }
        }
        settings
    }

    pub fn set(&self, key: &str, value: &Value) -> Result<(), Error> {
        Settings::default().apply(key, value)?;
        self.db.execute("INSERT OR REPLACE INTO settings VALUES (?1, ?2)", params![key, value.to_string()])?;
        Ok(())
    }

    fn rows<T>(&self, sql: &str, read: impl Fn(&rusqlite::Row) -> rusqlite::Result<T>) -> Vec<T> {
        let query = || -> rusqlite::Result<Vec<T>> {
            let mut statement = self.db.prepare(sql)?;
            let rows = statement.query_map([], |row| read(row))?;
            Ok(rows.filter_map(Result::ok).collect())
        };
        query().unwrap_or_default()
    }
}

enum Problem {
    Io,
    Database(rusqlite::Error),
    Incomplete,
}

impl From<rusqlite::Error> for Problem {
    fn from(e: rusqlite::Error) -> Self {
        Problem::Database(e)
    }
}

impl Problem {
    fn is_damage(&self) -> bool {
        match self {
            Problem::Io => false,
            Problem::Incomplete => true,
            Problem::Database(e) => {
                matches!(e.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt))
            }
        }
    }
}

fn open_file(folder: &Path, file: &Path) -> Result<(Connection, Origin), Problem> {
    std::fs::create_dir_all(folder).map_err(|_| Problem::Io)?;
    let db = Connection::open(file)?;
    db.busy_timeout(Duration::from_millis(500))?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > VERSION {
        return Ok((in_memory(), Origin::NewerVersion));
    }
    if version > 0 {
        // Every older version has these tables. What came later is only added.
        let check: String = db.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        let tables: i64 = db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('programs', 'icons', 'settings')",
            [],
            |row| row.get(0),
        )?;
        if check != "ok" || tables != 3 {
            return Err(Problem::Incomplete);
        }
        if version < VERSION {
            db.execute_batch(&format!("BEGIN; {TABLES} COMMIT;"))?;
        }
        return Ok((db, Origin::Existing));
    }
    db.execute_batch(&format!("BEGIN; {TABLES} COMMIT;"))?;
    Ok((db, Origin::New))
}

fn in_memory() -> Connection {
    let db = Connection::open_in_memory().expect("SQLite works in memory");
    db.execute_batch(TABLES).expect("the tables are tested");
    db
}

/// The journal goes with its file, otherwise SQLite would apply it to the new one.
fn put_aside(folder: &Path) -> bool {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let aside = |end: &str| {
        std::fs::rename(folder.join(format!("{FILE}{end}")), folder.join(format!("janitor-damaged-{time}.db{end}")))
    };
    let _ = aside("-journal");
    aside("").is_ok()
}
