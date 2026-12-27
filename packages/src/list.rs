//! A list of apps in a file, to have them all on another PC. The format is that of UniGetUI, so each of the two can
//! open what the other one saved.
//!
//! Such a file comes from somewhere else, and it can bring commands that UniGetUI runs around an installation. Only
//! the name, the place and the version of an app are ever taken out of it.

use crate::extras;
use crate::managers::Manager;
use crate::run::is_id;
use serde_json::{json, Value};
use std::collections::HashSet;

pub const MOST_BYTES: usize = 5 * 1024 * 1024;
const MOST_APPS: usize = 5000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// As everywhere in Janitor: `Git.Git`, `npm:typescript`.
    pub id: String,
    pub name: String,
    pub version: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub apps: Vec<Wanted>,
    /// Names of those that Janitor does not know a way to.
    pub ignored: Vec<String>,
    /// Whether the file wanted to run something of its own. That was left out.
    pub commands: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    TooBig,
    NotAList,
}

impl Unreadable {
    pub fn note(self) -> &'static str {
        match self {
            Self::TooBig => "tooBig",
            Self::NotAList => "notAList",
        }
    }
}

const WINGET: &str = "Winget";
const OWN: &str = "Janitor";
/// What UniGetUI writes there itself, so that nobody wonders about the second part of our file.
const NOT_FOR_ALL: &str = "Incompatible packages cannot be installed from UniGetUI, either because they came from a local \
source (for example Local PC) or because the package manager was unavailable. Nevertheless, they have been listed here for \
logging purposes.";

/// The names that UniGetUI has for a manager and for the place it takes its packages from.
fn words(manager: Manager) -> Option<(&'static str, &'static str)> {
    Some(match manager {
        Manager::Scoop => ("Scoop", "main"),
        Manager::Choco => ("Chocolatey", "community"),
        Manager::Store => ("MicrosoftStore", "MicrosoftStore"),
        Manager::Npm => ("Npm", "npm"),
        // It does not know this one and says so.
        Manager::Pnpm => ("Pnpm", "npm"),
        Manager::Bun => ("Bun", "Bun"),
        Manager::Pip => ("Pip", "pip"),
        Manager::Uv => ("Uv", "uv"),
        Manager::Dotnet => (".NET Tool", "nuget.org"),
        Manager::Cargo => ("Cargo", "crates.io"),
        Manager::Ps5 => ("PowerShell", "PSGallery"),
        Manager::Ps7 => ("PowerShell7", "PSGallery"),
        Manager::Vcpkg => ("vcpkg", ""),
        Manager::Brew => ("Homebrew", "Homebrew"),
        Manager::Snap => ("Snap", "snapcraft"),
        Manager::Apt => ("Apt", "apt"),
        Manager::Wsl => return None,
    })
}

/// These can have places of somebody's own. The same name in the public place is then a different package.
fn is_public(manager: Manager, source: &str) -> bool {
    let own = matches!(manager, Manager::Choco | Manager::Dotnet | Manager::Ps5 | Manager::Ps7);
    !own || source.is_empty() || words(manager).is_some_and(|(_, public)| source.eq_ignore_ascii_case(public))
}

pub fn write(apps: &[Wanted]) -> String {
    let (mut packages, mut others) = (Vec::new(), Vec::new());
    for app in apps {
        let (id, manager, source, part) = match Manager::of(&app.id) {
            Some((manager, name)) => {
                let Some((manager, source)) = words(manager) else { continue };
                (name, manager, source, &mut packages)
            }
            None if is_id(&app.id) => (app.id.as_str(), WINGET, "winget", &mut packages),
            None => (app.id.as_str(), OWN, OWN, &mut others),
        };
        part.push(json!({ "Id": id, "Name": app.name, "Version": app.version, "Source": source, "ManagerName": manager }));
    }
    let file = json!({
        "export_version": 3, "packages": packages, "incompatible_packages_info": NOT_FOR_ALL, "incompatible_packages": others,
    });
    serde_json::to_string_pretty(&file).expect("only texts and a number")
}

/// Older files have numbers where a text should be, such as a version `24.09`.
fn text(entry: &Value, key: &str) -> String {
    match &entry[key] {
        Value::String(text) => text.trim().to_string(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// Without signs that move or hide the text around them.
fn plain(text: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    text.chars().filter(|c| !hidden(*c)).take(100).collect()
}

/// The id in Janitor, if there is a way to this one.
fn id_of(entry: &Value) -> Option<String> {
    let (id, manager, source) = (text(entry, "Id"), text(entry, "ManagerName"), text(entry, "Source"));
    if manager == OWN {
        return extras::find(&id).filter(|e| e.comes()).map(|e| e.id.clone());
    }
    let is_winget = manager.eq_ignore_ascii_case(WINGET);
    if is_winget && !source.eq_ignore_ascii_case("msstore") {
        return ((source.is_empty() || source.eq_ignore_ascii_case(WINGET)) && is_id(&id)).then_some(id);
    }
    let named = |m: &Manager| words(*m).is_some_and(|(name, _)| name.eq_ignore_ascii_case(&manager));
    let manager = if is_winget { Manager::Store } else { Manager::ALL.into_iter().find(named)? };
    (is_public(manager, &source) && manager.allows(&id)).then(|| manager.id(&id))
}

fn wants_to_run(entry: &Value) -> bool {
    let says = |v: &Value| v.as_str().is_some_and(|t| !t.trim().is_empty());
    entry["InstallationOptions"].as_object().is_some_and(|options| {
        options.iter().any(|(key, value)| {
            let runs = key.ends_with("Command") || key.starts_with("CustomParameters") || key == "KillBeforeOperation";
            runs && (says(value) || value.as_array().is_some_and(|all| all.iter().any(says)))
        })
    })
}

pub fn read(text_of_file: &str) -> Result<Opened, Unreadable> {
    if text_of_file.len() > MOST_BYTES {
        return Err(Unreadable::TooBig);
    }
    let file: Value = serde_json::from_str(text_of_file.trim_start_matches('\u{feff}')).map_err(|_| Unreadable::NotAList)?;
    let packages = file["packages"].as_array().ok_or(Unreadable::NotAList)?;
    let others = file["incompatible_packages"].as_array().map_or(&[][..], Vec::as_slice);
    if packages.len() + others.len() > MOST_APPS {
        return Err(Unreadable::TooBig);
    }
    let mut opened = Opened::default();
    let mut seen = HashSet::new();
    for entry in packages.iter().chain(others) {
        opened.commands |= wants_to_run(entry);
        let name = Some(plain(&text(entry, "Name"))).filter(|n| !n.is_empty()).unwrap_or_else(|| plain(&text(entry, "Id")));
        match id_of(entry) {
            Some(id) if seen.insert(id.to_ascii_lowercase()) => {
                opened.apps.push(Wanted { id, name, version: plain(&text(entry, "Version")) });
            }
            Some(_) => {}
            None => opened.ignored.push(name),
        }
    }
    Ok(opened)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(id: &str, name: &str, version: &str) -> Wanted {
        Wanted { id: id.into(), name: name.into(), version: version.into() }
    }

    fn one(manager: &str, source: &str, id: &str) -> String {
        json!({ "export_version": 3, "packages": [{ "Id": id, "Name": "It", "Version": "1", "Source": source, "ManagerName": manager }] })
            .to_string()
    }

    #[test]
    fn what_was_saved_can_be_opened_again() {
        let extra = &extras::all()[0];
        let mut apps = vec![wanted("Git.Git", "Git", "2.52.0"), wanted(&extra.id, &extra.name, "")];
        apps.extend(
            Manager::ALL.into_iter().filter(|m| *m != Manager::Wsl).map(|m| {
                let name = if m == Manager::Store { "9NBLGGH4NNS1" } else { "abc" };
                wanted(&m.id(name), "An app", "1.0")
            }),
        );
        let mut opened = read(&write(&apps)).unwrap();
        assert!(!opened.commands && opened.ignored.is_empty(), "{opened:?}");
        // What only Janitor knows stands in a part of its own.
        apps.sort_by(|a, b| a.id.cmp(&b.id));
        opened.apps.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(opened.apps, apps);
    }

    #[test]
    fn unigetui_finds_its_own_words_in_our_file() {
        let extra = &extras::all()[0];
        let apps = [wanted("Git.Git", "Git", "2.52.0"), wanted("dotnet:dotnet-ef", "dotnet-ef", "10.0.1"), wanted(&extra.id, "Mine", "")];
        let file: Value = serde_json::from_str(&write(&apps)).unwrap();
        assert_eq!(file["export_version"], 3);
        let git = json!({ "Id": "Git.Git", "Name": "Git", "Version": "2.52.0", "Source": "winget", "ManagerName": "Winget" });
        assert_eq!(file["packages"][0], git);
        assert_eq!(file["packages"][1]["ManagerName"], ".NET Tool");
        assert_eq!(file["packages"].as_array().unwrap().len(), 2);
        assert_eq!(file["incompatible_packages"][0]["ManagerName"], "Janitor");
    }

    /// The package is the one in UniGetUI's own test `FromYamlWithNumericLookingValues`, as its JSON.
    #[test]
    fn a_file_of_unigetui_can_be_opened_and_its_commands_are_never_kept() {
        let text = r#"{ "export_version": 2.1, "packages": [
            { "Id": "7zip.7zip", "Name": "7-Zip", "Version": 24.09, "Source": "winget", "ManagerName": "Winget",
              "InstallationOptions": { "OverridesNextLevelOpts": true, "RunAsAdministrator": true, "Version": "24.08",
                "SkipMinorUpdatesLevel": 2, "CustomParameters_Install": ["--threads", "4"], "PreInstallCommand": "calc" },
              "Updates": { "UpdatesIgnored": false, "IgnoredVersion": "25.00" } },
            { "Id": "typescript", "Name": "Typescript", "Version": "6.0.1", "Source": "npm", "ManagerName": "Npm" }
          ], "incompatible_packages_info": "hey", "incompatible_packages": [{ "Id": "Local.App", "Name": "Local App" }] }"#;
        let opened = read(text).unwrap();
        assert_eq!(opened.apps, [wanted("7zip.7zip", "7-Zip", "24.09"), wanted("npm:typescript", "Typescript", "6.0.1")]);
        assert_eq!(opened.ignored, ["Local App"]);
        assert!(opened.commands);
        let again = write(&opened.apps);
        assert!(!again.contains("calc") && !again.contains("threads") && !again.contains("RunAsAdministrator"), "{again}");
    }

    #[test]
    fn empty_wishes_of_a_file_are_no_commands() {
        let text = r#"{ "packages": [{ "Id": "Git.Git", "ManagerName": "Winget", "Source": "winget",
            "InstallationOptions": { "PreInstallCommand": "", "CustomParameters_Install": [], "KillBeforeOperation": [""] } }] }"#;
        let opened = read(text).unwrap();
        assert_eq!(opened.apps, [wanted("Git.Git", "Git.Git", "")]);
        assert!(!opened.commands);
        for wish in [r#""PostUpdateCommand": "x""#, r#""KillBeforeOperation": ["x"]"#, r#""CustomParameters_Update": ["x"]"#] {
            let text = format!(r#"{{ "packages": [{{ "Id": "Git.Git", "ManagerName": "Winget", "InstallationOptions": {{ {wish} }} }}] }}"#);
            assert!(read(&text).unwrap().commands, "{wish}");
        }
    }

    #[test]
    fn a_name_that_is_more_than_a_name_is_ignored() {
        for (manager, bad) in [
            ("Winget", "-g"), ("Winget", "foo & calc"), ("Winget", r"ARP\Machine\X64\Git"), ("Npm", "../x"), ("Npm", "https://a.b/c.tgz"),
            ("Pip", "a%PATH%"), ("Scoop", "a.json"), ("Chocolatey", "all"), ("MicrosoftStore", "Contoso"), ("Flatpak", "org.gimp.GIMP"),
            ("Janitor", "made-up"), ("Janitor", "skill:claude-mem"), ("", "Git.Git"),
        ] {
            let opened = read(&one(manager, "", bad)).unwrap();
            assert_eq!((opened.apps, opened.ignored), (vec![], vec!["It".to_string()]), "{manager} {bad}");
        }
    }

    /// The public one of the same name can be from somebody else.
    #[test]
    fn a_package_from_a_place_of_its_own_is_ignored() {
        for (manager, own) in [("Winget", "contoso"), ("Chocolatey", "contoso"), (".NET Tool", "contoso"), ("PowerShell", "contoso")] {
            assert!(read(&one(manager, own, "abc")).unwrap().apps.is_empty(), "{manager}");
        }
        assert_eq!(read(&one(".NET Tool", "nuget.org", "abc")).unwrap().apps[0].id, "dotnet:abc");
        assert_eq!(read(&one("Scoop", "extras", "abc")).unwrap().apps[0].id, "scoop:abc");
    }

    #[test]
    fn the_store_was_once_a_source_of_winget() {
        assert_eq!(read(&one("Winget", "msstore", "9NBLGGH4NNS1")).unwrap().apps[0].id, "store:9NBLGGH4NNS1");
        assert_eq!(read(&one("MicrosoftStore", "", "9NBLGGH4NNS1")).unwrap().apps[0].id, "store:9NBLGGH4NNS1");
        assert_eq!(read(&one("winget", "Winget", "Git.Git")).unwrap().apps[0].id, "Git.Git");
    }

    #[test]
    fn an_app_that_is_there_twice_comes_once() {
        let twice = json!({ "packages": [
            { "Id": "Git.Git", "ManagerName": "Winget" }, { "Id": "git.git", "ManagerName": "Winget" },
            { "Id": "typescript", "ManagerName": "Npm" }, { "Id": "typescript", "ManagerName": "Bun" },
        ] });
        let ids: Vec<_> = read(&twice.to_string()).unwrap().apps.into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["Git.Git", "npm:typescript", "bun:typescript"]);
    }

    #[test]
    fn a_name_cannot_break_the_page() {
        let text = json!({ "packages": [{ "Id": "Git.Git", "ManagerName": "Winget", "Name": format!("a\n\u{202e}b{}", "x".repeat(900)), "Version": "1\t0" }] });
        let app = read(&text.to_string()).unwrap().apps.remove(0);
        assert!(app.name.starts_with("abx") && app.name.chars().count() == 100, "{}", app.name);
        assert_eq!(app.version, "10");
    }

    #[test]
    fn something_else_or_too_much_gets_one_reason() {
        for bad in ["", "hello", "[]", "{}", "{\"packages\": 5}", "export_version: 2.1\npackages: []", "<SerializableBundle/>"] {
            assert_eq!(read(bad), Err(Unreadable::NotAList), "{bad}");
        }
        assert_eq!(read("\u{feff}{\"packages\": []}"), Ok(Opened::default()));
        assert_eq!(read(&" ".repeat(MOST_BYTES + 1)), Err(Unreadable::TooBig));
        let many = |n: usize| json!({ "packages": vec![json!({ "Id": "Git.Git", "ManagerName": "Winget" }); n] }).to_string();
        assert!(read(&many(MOST_APPS)).is_ok());
        assert_eq!(read(&many(MOST_APPS + 1)), Err(Unreadable::TooBig));
    }
}
