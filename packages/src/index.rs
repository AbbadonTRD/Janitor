//! Everything winget has, from the list it keeps on this PC. Looking through it needs no network.
//! Its format belongs to winget. If it is not the expected one that is an error, and winget itself has to be asked.

use rusqlite::{Connection, OpenFlags};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use windows::Management::Deployment::PackageManager;
use windows_core::HSTRING;

const FAMILY: &str = "Microsoft.Winget.Source_8wekyb3d8bbwe";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("winget has no list on this PC")]
    Missing,
    #[error("the list has another format: {0}")]
    Format(String),
    #[error("the list cannot be read: {0}")]
    Read(#[from] rusqlite::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Names, id and tags once more, in small letters and with one space between words.
    plain: Plain,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Plain {
    name: String,
    id: String,
    moniker: String,
    tags: String,
}

/// Where the list lies. winget moves it with every new one.
pub fn place() -> Option<PathBuf> {
    let found = PackageManager::new()
        .ok()?
        .FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(FAMILY))
        .ok()?;
    found
        .into_iter()
        .filter_map(|p| p.InstalledPath().ok())
        .map(|folder| Path::new(&folder.to_string()).join("Public").join("index.db"))
        .find(|file| file.is_file())
}

/// All apps, by name.
pub struct Index(Vec<Listed>);

impl Index {
    pub fn read(file: &Path) -> Result<Self, Error> {
        if !file.is_file() {
            return Err(Error::Missing);
        }
        // Nobody may write in that folder, so SQLite must not want to put anything next to it.
        let list = Connection::open_with_flags(
            address(file),
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let version: String =
            list.query_row("SELECT value FROM metadata WHERE name = 'majorVersion'", [], |r| r.get(0))?;
        if version != "2" {
            return Err(Error::Format(version));
        }
        let mut tags: HashMap<i64, String> = HashMap::new();
        for question in [
            "SELECT m.package, t.tag FROM tags2_map m JOIN tags2 t ON t.rowid = m.tag",
            "SELECT m.package, c.command FROM commands2_map m JOIN commands2 c ON c.rowid = m.command",
        ] {
            let mut rows = list.prepare(question)?;
            let mut rows = rows.query([])?;
            while let Some(row) = rows.next()? {
                let all = tags.entry(row.get(0)?).or_default();
                *all += &plain(&row.get::<_, String>(1)?);
                all.push(' ');
            }
        }
        let mut rows = list.prepare("SELECT rowid, id, name, moniker, latest_version FROM packages")?;
        let mut all: Vec<Listed> = rows
            .query_map([], |r| {
                let (id, name): (String, String) = (r.get(1)?, r.get(2)?);
                Ok(Listed {
                    plain: Plain {
                        name: plain(&name),
                        id: plain(&id),
                        moniker: plain(&r.get::<_, Option<String>>(3)?.unwrap_or_default()),
                        tags: tags.remove(&r.get(0)?).unwrap_or_default(),
                    },
                    name: if name.trim().is_empty() { id.clone() } else { name },
                    version: r.get(4)?,
                    id,
                })
            })?
            .collect::<Result<_, _>>()?;
        // Letters first, then numbers, then all other scripts.
        let kind = |a: &Listed| match a.plain.name.chars().next() {
            Some('a'..='z') => 0,
            Some('0'..='9') => 1,
            _ => 2,
        };
        all.sort_by(|a, b| (kind(a), &a.plain.name, &a.id).cmp(&(kind(b), &b.plain.name, &b.id)));
        Ok(Self(all))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn part(&self, start: usize, most: usize) -> &[Listed] {
        let start = start.min(self.0.len());
        &self.0[start..(start + most).min(self.0.len())]
    }

    /// The best ones first, and how many there are altogether.
    pub fn search(&self, query: &str, most: usize) -> (Vec<&Listed>, usize) {
        let query = plain(query);
        if query.is_empty() {
            return (Vec::new(), 0);
        }
        let mut found: Vec<_> = self.0.iter().filter_map(|a| Some((Reverse(fits(&a.plain, &query)?), a))).collect();
        found.sort_by(|(x, a), (y, b)| {
            (x, a.plain.name.len(), &a.plain.name).cmp(&(y, b.plain.name.len(), &b.plain.name))
        });
        let total = found.len();
        (found.into_iter().take(most).map(|(_, a)| a).collect(), total)
    }
}

/// How well an app fits, more is better. Nothing if it does not.
fn fits(app: &Plain, query: &str) -> Option<u8> {
    let tight = |text: &str| text.replace(' ', "");
    let wanted = tight(query);
    let (maker, own) = app.id.split_once(' ').unwrap_or_default();
    if [&app.name, &app.moniker].iter().any(|n| tight(n) == wanted) || app.id == query {
        return Some(7);
    }
    let begins = |text: &str, word: &str| text.split(' ').any(|w| w.starts_with(word));
    let every = |fits: &dyn Fn(&str) -> bool| query.split(' ').all(fits);
    if app.name.strip_prefix(query).is_some_and(|rest| rest.starts_with(' ')) || tight(own) == wanted {
        return Some(6);
    }
    if app.name.starts_with(query) || maker == query {
        return Some(5);
    }
    if every(&|w| begins(&app.name, w)) {
        return Some(4);
    }
    if every(&|w| begins(&app.name, w) || begins(&app.id, w)) {
        return Some(3);
    }
    if tight(&app.name).contains(&wanted) || tight(&app.id).contains(&wanted) {
        return Some(2);
    }
    if every(&|w| begins(&app.name, w) || begins(&app.id, w) || app.tags.split(' ').any(|t| t == w)) {
        return Some(1);
    }
    every(&|w| [&app.name, &app.id, &app.tags].iter().any(|text| text.contains(w))).then_some(0)
}

/// Small letters and one space between words. What belongs to names such as C++ and C# stays.
fn plain(text: &str) -> String {
    let small = text.to_lowercase();
    let words = small.split(|c: char| !(c.is_alphanumeric() || matches!(c, '+' | '#')));
    words.filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn address(file: &Path) -> String {
    let path: String = file
        .to_string_lossy()
        .chars()
        .map(|c| match c {
            '\\' => "/".into(),
            '%' => "%25".into(),
            '?' => "%3f".into(),
            '#' => "%23".into(),
            c => c.to_string(),
        })
        .collect();
    format!("file:///{path}?immutable=1")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(folder: &Path, version: &str) -> PathBuf {
        // The characters that mean something in an address.
        let file = folder.join("a #1 50% list.db");
        let db = Connection::open(&file).unwrap();
        db.execute_batch(
            "CREATE TABLE metadata(name TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) WITHOUT ROWID;
             CREATE TABLE packages(rowid INTEGER PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL, moniker TEXT,
               latest_version TEXT NOT NULL, arp_min_version TEXT, arp_max_version TEXT, hash BLOB);
             CREATE TABLE tags2(rowid INTEGER PRIMARY KEY, tag TEXT NOT NULL);
             CREATE TABLE tags2_map(tag INT64 NOT NULL, package INT64 NOT NULL, PRIMARY KEY(tag, package)) WITHOUT ROWID;
             CREATE TABLE commands2(rowid INTEGER PRIMARY KEY, command TEXT NOT NULL);
             CREATE TABLE commands2_map(command INT64 NOT NULL, package INT64 NOT NULL, PRIMARY KEY(command, package)) WITHOUT ROWID;",
        )
        .unwrap();
        db.execute("INSERT INTO metadata VALUES ('majorVersion', ?1)", [version]).unwrap();
        let apps = [
            ("SJTU.CanvasHelper", "SJTU Canvas Helper", None),
            ("Canva.Affinity", "Affinity", Some("affinity")),
            ("Canva.Canva", "Canva", None),
            ("Docker.DockerCLI", "Docker CLI", None),
            ("Docker.DockerDesktop", "Docker Desktop", Some("docker")),
            ("GitHub.GitHubDesktop", "GitHub Desktop", Some("github-desktop")),
            ("Microsoft.VisualStudioCode", "Microsoft Visual Studio Code", Some("vscode")),
            ("BurntSushi.ripgrep.MSVC", "RipGrep MSVC", Some("ripgrep")),
            ("Notepad++.Notepad++", "Notepad++", None),
            ("7zip.7zip", "7-Zip", Some("7zip")),
            ("Lanhu.Lanhu", "蓝湖", None),
            ("Bosyun.BoardMix", "BoardMix", None),
        ];
        for (i, (id, name, moniker)) in apps.into_iter().enumerate() {
            db.execute(
                "INSERT INTO packages(rowid, id, name, moniker, latest_version) VALUES (?1, ?2, ?3, ?4, '1.0')",
                (i as i64 + 1, id, name, moniker),
            )
            .unwrap();
        }
        db.execute_batch(
            "INSERT INTO tags2 VALUES (1, 'canvas'); INSERT INTO tags2_map VALUES (1, 12), (1, 1);
             INSERT INTO commands2 VALUES (1, 'rg'); INSERT INTO commands2_map VALUES (1, 8);",
        )
        .unwrap();
        file
    }

    fn names(index: &Index, query: &str) -> Vec<String> {
        index.search(query, 20).0.into_iter().map(|a| a.name.clone()).collect()
    }

    #[test]
    fn what_is_meant_comes_first() {
        let folder = tempfile::tempdir().unwrap();
        let index = Index::read(&list(folder.path(), "2")).unwrap();
        assert_eq!(names(&index, "canva"), ["Canva", "Affinity", "SJTU Canvas Helper", "BoardMix"]);
        assert_eq!(names(&index, " Docker "), ["Docker Desktop", "Docker CLI"]);
        assert_eq!(names(&index, "docker desk"), ["Docker Desktop"]);
        for query in ["github desktop", "githubdesktop", "GitHub.GitHubDesktop", "desktop github"] {
            assert_eq!(names(&index, query), ["GitHub Desktop"], "{query}");
        }
        assert_eq!(names(&index, "vs code"), ["Microsoft Visual Studio Code"]);
        assert_eq!(names(&index, "rg")[0], "RipGrep MSVC");
        assert_eq!(names(&index, "notepad++"), ["Notepad++"]);
        assert_eq!(names(&index, "7-zip"), ["7-Zip"]);
        assert_eq!(names(&index, "蓝"), ["蓝湖"]);
        assert!(names(&index, "photoshop").is_empty() && names(&index, " - ").is_empty());
    }

    #[test]
    fn counts_all_but_shows_no_more_than_wanted() {
        let folder = tempfile::tempdir().unwrap();
        let index = Index::read(&list(folder.path(), "2")).unwrap();
        let (few, total) = index.search("canva", 2);
        assert_eq!((few.len(), total), (2, 4));
        assert_eq!(index.len(), 12);
        let order: Vec<_> = index.part(0, 99).iter().map(|a| a.name.as_str()).collect();
        assert_eq!((order[0], order[1], order[10], order[11]), ("Affinity", "BoardMix", "7-Zip", "蓝湖"));
        assert_eq!(index.part(10, 5).len(), 2);
        assert!(index.part(99, 5).is_empty());
    }

    #[test]
    fn another_format_is_an_error_and_never_an_empty_list() {
        let folder = tempfile::tempdir().unwrap();
        assert!(matches!(Index::read(&folder.path().join("none.db")), Err(Error::Missing)));
        assert!(matches!(Index::read(&list(folder.path(), "3")), Err(Error::Format(v)) if v == "3"));
        let odd = folder.path().join("odd.db");
        std::fs::write(&odd, "nothing SQLite knows").unwrap();
        assert!(matches!(Index::read(&odd), Err(Error::Read(_))));
    }
}
