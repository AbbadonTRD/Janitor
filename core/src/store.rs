//! Apps from the Microsoft Store and other packaged apps.

use crate::classify::Rules;
use crate::location::{clean, is_inside};
use crate::model::{Kind, Program, ProgramId, Removal, Root};
use crate::Error;
use windows::core::HSTRING;
use windows::ApplicationModel::{Package as WindowsPackage, PackageId, PackageSignatureKind};
use windows::Management::Deployment::PackageManager;

#[derive(Debug, Clone, Default)]
pub struct Package {
    pub family: String,
    pub package_name: String,
    pub title: String,
    pub publisher: Option<String>,
    pub version: String,
    /// Its own folder, and the folder of the program it belongs to.
    pub places: Vec<String>,
    pub icon: Option<String>,
    pub installed: Option<String>,
    pub system: bool,
    pub framework: bool,
    pub resource: bool,
    pub optional: bool,
    pub start_menu: bool,
}

/// Shown is what a person would find in the start menu and not already in the list.
pub fn keep(p: &Package, hidden: &[String], existing: &[Program]) -> bool {
    let known = |place: &String| {
        existing.iter().filter_map(|e| e.location.as_ref()).any(|location| is_inside(place, location))
    };
    p.start_menu
        && !(p.system || p.framework || p.resource || p.optional)
        && !hidden.iter().any(|h| h.eq_ignore_ascii_case(&p.package_name))
        && !p.places.iter().any(known)
}

/// Packages of this account. One that cannot be read is skipped.
pub fn read(rules: &Rules, existing: &[Program]) -> Result<Vec<Program>, Error> {
    let packages = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
    Ok(packages
        .into_iter()
        .filter_map(|p| describe(&p).ok())
        .filter(|p| keep(p, &rules.hidden, existing))
        .map(|p| program(p, rules))
        .collect())
}

/// Quick look whether this account still has an app.
pub fn is_installed(family: &str) -> Result<bool, Error> {
    let found = PackageManager::new()?
        .FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family))?;
    Ok(found.First()?.HasCurrent()?)
}

/// The version of a packaged app that this account has.
pub fn version(family: &str) -> Option<String> {
    if family.is_empty() {
        return None;
    }
    let found = PackageManager::new().ok()?.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family)).ok()?;
    number(&found.into_iter().next()?.Id().ok()?).ok()
}

fn number(id: &PackageId) -> windows::core::Result<String> {
    let v = id.Version()?;
    Ok(format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision))
}

/// A person knows an app by its name in the start menu. If it has several there, only its own fits all of them.
fn title(first: String, many: bool, own: impl FnOnce() -> Option<String>) -> String {
    if many { own().filter(|n| is_real_text(n)).unwrap_or(first) } else { first }
}

fn describe(p: &WindowsPackage) -> windows::core::Result<Package> {
    let id = p.Id()?;
    let mut package = Package {
        family: id.FamilyName()?.to_string(),
        package_name: id.Name()?.to_string(),
        version: number(&id)?,
        system: p.SignatureKind()? == PackageSignatureKind::System,
        framework: p.IsFramework()?,
        resource: p.IsResourcePackage()?,
        optional: p.IsOptional()?,
        ..Default::default()
    };
    if package.system || package.framework || package.resource || package.optional {
        return Ok(package); // Asking for the rest is slow and not needed.
    }
    let entries = p.GetAppListEntries()?;
    if entries.Size()? == 0 {
        return Ok(package);
    }
    package.start_menu = true;
    let first = entries.GetAt(0)?.DisplayInfo()?.DisplayName()?.to_string();
    package.title = title(first, entries.Size()? > 1, || p.DisplayName().ok().map(|n| n.to_string()));
    package.publisher = p.PublisherDisplayName().ok().map(|n| n.to_string()).filter(|n| is_real_text(n));
    package.installed = p.InstalledDate().ok().map(|d| day(d.UniversalTime));
    package.icon = p.Logo().ok().and_then(|uri| uri.RawUri().ok()).and_then(|uri| {
        let uri = uri.to_string();
        clean(uri.strip_prefix("file:///").unwrap_or(&uri))
    });
    let own = p.InstalledPath();
    let external = p.EffectiveExternalPath();
    package.places = [own, external].into_iter().flatten().filter_map(|path| clean(&path.to_string())).collect();
    Ok(package)
}

/// Some packages return the name of a text instead of the text.
fn is_real_text(text: &str) -> bool {
    !text.trim().is_empty() && !text.starts_with("ms-resource:")
}

/// `YYYY-MM-DD` from 100 ns steps since 1601.
fn day(ticks: i64) -> String {
    // Civil date from a day count, counted from 0000-03-01 (Howard Hinnant).
    let days = ticks.div_euclid(864_000_000_000) + 584_694;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{:02}", doy - (153 * mp + 2) / 5 + 1)
}

fn program(p: Package, rules: &Rules) -> Program {
    let name = if is_real_text(&p.title) { p.title } else { p.package_name };
    Program {
        group: rules.group(&name, p.publisher.as_deref().unwrap_or(""), &p.family),
        id: ProgramId { root: Root::Store, name: p.family },
        name,
        version: Some(p.version),
        publisher: p.publisher,
        size_kb: None,
        size_measured: false,
        installed: p.installed,
        location: p.places.into_iter().next(),
        command: None,
        quiet_command: None,
        icon_source: p.icon,
        kind: Kind::Store,
        removal: Removal::Silent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows itself has packages on every PC.
    #[test]
    fn windows_knows_the_version_of_a_package() {
        let any = PackageManager::new().unwrap().FindPackagesByUserSecurityId(&HSTRING::new()).unwrap().into_iter().next().unwrap();
        let (id, v) = (any.Id().unwrap(), any.Id().unwrap().Version().unwrap());
        let family = id.FamilyName().unwrap().to_string();
        assert_eq!(version(&family), Some(format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision)));
        assert_eq!((version("Nobody.HasThis_8wekyb3d8bbwe"), version("{not a family}"), version("")), (None, None, None));
    }

    /// Sysinternals Suite brings dozens of programs, and was called like the first of them.
    #[test]
    fn a_package_with_many_programs_has_its_own_name() {
        let name = |first: &str, many: bool, own: Option<&str>| title(first.into(), many, || own.map(str::to_string));
        assert_eq!(name("AccessEnum", true, Some("Sysinternals Suite")), "Sysinternals Suite");
        assert_eq!(name("AccessEnum", true, Some("ms-resource:Name")), "AccessEnum");
        assert_eq!(name("AccessEnum", true, None), "AccessEnum");
        assert_eq!(name("Terminal", false, Some("Windows Terminal")), "Terminal");
    }

    #[test]
    fn days_since_1601() {
        const DAY: i64 = 864_000_000_000;
        assert_eq!(day(0), "1601-01-01");
        assert_eq!(day(134_774 * DAY), "1970-01-01");
        assert_eq!(day((134_774 + 20_809) * DAY - 1), "2026-12-21");
        assert_eq!(day((134_774 + 19_782) * DAY), "2024-02-29");
    }
}
