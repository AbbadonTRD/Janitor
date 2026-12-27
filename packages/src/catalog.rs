//! Asks winget what it knows. Installs nothing.

use crate::apps::{built_in, App};
use crate::bindings::Microsoft::Management::Deployment::*;
use crate::index::{Index, Listed};
use crate::managers::Manager;
use crate::version::{is_there, is_unknown};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED,
};
use windows_core::{Interface, GUID, HSTRING};

const MANAGER: GUID = GUID::from_u128(0xC53A4F16_787E_42A4_B304_29EFFB4BF597);
const FIND: GUID = GUID::from_u128(0x572DED96_9C60_4526_8F92_EE7D91D38C1A);
const COMPOSITE: GUID = GUID::from_u128(0x526534B8_7E46_47C8_8416_B1685C327D37);
const FILTER: GUID = GUID::from_u128(0xD02C9DAF_99DC_429C_B503_4E504E4AB000);
const INSTALL: GUID = GUID::from_u128(0x1095F097_EB96_453B_B4E6_1613637F3B14);
const MOST_HITS: u32 = 20;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("winget did not answer: {0}")]
    Windows(#[from] windows_core::Error),
    #[error("the source did not connect: {0}")]
    Connection(i32),
    #[error("the search failed: {0}")]
    Search(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    User,
    Machine,
    Unknown,
}

impl Scope {
    /// winget calls the whole PC "Machine" on its command line and "System" where it is asked about
    /// what is installed.
    pub fn from_winget(word: &str) -> Self {
        match word.to_ascii_lowercase().as_str() {
            "user" => Scope::User,
            "system" | "machine" => Scope::Machine,
            _ => Scope::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub id: String,
    pub source: String,
    pub name: String,
    pub from: String,
    pub to: String,
    pub scope: Scope,
    pub unknown_version: bool,
    /// Names in the registry and the Store that belong to it.
    #[serde(skip)]
    pub keys: Vec<String>,
    /// Only for portable packages: where it lies now.
    #[serde(skip)]
    pub location: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub group: Option<String>,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub installed: Option<String>,
    /// For whom winget would install it. `Machine` only if that is what winget chooses by itself.
    /// Nothing until winget has been asked, which needs the network once per app.
    pub scope: Option<Scope>,
}

/// Many vendors also offer an installer for the whole PC, but then Windows would ask where it does not have to.
fn scope_of(chosen: PackageInstallerScope, elevation: ElevationRequirement) -> Scope {
    if chosen == PackageInstallerScope::System && elevation != ElevationRequirement::ElevationProhibited {
        Scope::Machine
    } else {
        Scope::Unknown
    }
}

fn scope(version: &PackageVersionInfo) -> windows_core::Result<Scope> {
    let chosen = version.GetApplicableInstaller(&create::<InstallOptions>(&INSTALL)?)?;
    Ok(scope_of(chosen.Scope()?, chosen.ElevationRequirement()?))
}

fn create<T: Interface>(class: &GUID) -> windows_core::Result<T> {
    // SAFETY: COM is ready on this thread, the class belongs to winget. Repeating the first call is harmless.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(class, None, CLSCTX_LOCAL_SERVER)
    }
}

fn connect(behavior: CompositeSearchBehavior) -> Result<PackageCatalog, Error> {
    connect_to(PredefinedPackageCatalog::OpenWindowsCatalog, behavior)
}

fn connect_to(source: PredefinedPackageCatalog, behavior: CompositeSearchBehavior) -> Result<PackageCatalog, Error> {
    let manager: PackageManager = create(&MANAGER)?;
    let options: CreateCompositePackageCatalogOptions = create(&COMPOSITE)?;
    let source = manager.GetPredefinedPackageCatalog(source)?;
    // The Store wants to know the region. The page with its switch says so. Older ones do not have this question.
    let _ = source.SetAcceptSourceAgreements(true);
    options.Catalogs()?.Append(&source)?;
    options.SetCompositeSearchBehavior(behavior)?;
    let result = manager
        .CreateCompositePackageCatalog(&options)?
        .ConnectAsync()?
        .join()?;
    match result.Status()? {
        ConnectResultStatus::Ok => Ok(result.PackageCatalog()?),
        status => Err(Error::Connection(status.0)),
    }
}

fn find(
    catalog: &PackageCatalog,
    options: &FindPackagesOptions,
) -> Result<Vec<CatalogPackage>, Error> {
    let result = catalog.FindPackages(options)?;
    let status = result.Status()?;
    if status != FindPackagesResultStatus::Ok {
        return Err(Error::Search(status.0));
    }
    let matches = result.Matches()?;
    // Going through it with `for` fails with E_NOINTERFACE, winget only answers single questions.
    (0..matches.Size()?)
        .map(|i| Ok(matches.GetAt(i)?.CatalogPackage()?))
        .collect()
}

fn filter(
    field: PackageMatchField,
    option: PackageFieldMatchOption,
    value: &str,
) -> windows_core::Result<PackageMatchFilter> {
    let filter: PackageMatchFilter = create(&FILTER)?;
    filter.SetField(field)?;
    filter.SetOption(option)?;
    filter.SetValue(&HSTRING::from(value))?;
    Ok(filter)
}

/// Everything winget has something newer for. An error never means that all is up to date.
pub fn updates() -> Result<Vec<Update>, Error> {
    let packages = find(
        &connect(CompositeSearchBehavior::LocalCatalogs)?,
        &create(&FIND)?,
    )?;
    let mut all = each(&packages, |package| if package.IsUpdateAvailable()? { update(package) } else { Ok(None) })?;
    all.sort_by_key(|u| u.name.to_lowercase());
    Ok(all)
}

/// Each question goes to another process, so several at once are faster.
fn each<T: Send>(
    packages: &[CatalogPackage],
    ask: impl Fn(&CatalogPackage) -> Result<Option<T>, Error> + Sync,
) -> Result<Vec<T>, Error> {
    let next = AtomicUsize::new(0);
    let parts: Vec<Result<Vec<T>, Error>> = std::thread::scope(|scope| {
        let work = || {
            // SAFETY: once per thread, before anything else.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut found = Vec::new();
            while let Some(package) = packages.get(next.fetch_add(1, Ordering::Relaxed)) {
                found.extend(ask(package)?);
            }
            Ok(found)
        };
        let threads: Vec<_> = (0..packages.len().min(8)).map(|_| scope.spawn(work)).collect();
        threads
            .into_iter()
            .map(|t| t.join().expect("no panic while reading"))
            .collect()
    });
    let mut all = Vec::new();
    for part in parts {
        all.extend(part?);
    }
    Ok(all)
}

pub struct There {
    pub version: String,
    /// As in [`Update`].
    pub keys: Vec<String>,
}

/// What is installed and in the list of winget, by id in small letters.
pub fn installed() -> Result<HashMap<String, There>, Error> {
    let packages = find(
        &connect(CompositeSearchBehavior::LocalCatalogs)?,
        &create(&FIND)?,
    )?;
    let found = each(&packages, |package| {
        let there = package.InstalledVersion();
        let version = there.as_ref().ok().and_then(|v| v.Version().ok()).unwrap_or_default().to_string();
        let keys = there.and_then(|v| keys(&v)).unwrap_or_default();
        Ok(Some((package.Id()?.to_string().to_lowercase(), There { version, keys })))
    })?;
    Ok(found.into_iter().collect())
}

/// How the program list names it: product codes and package family names.
fn keys(installed: &PackageVersionInfo) -> windows::core::Result<Vec<String>> {
    let mut keys = Vec::new();
    for list in [installed.ProductCodes(), installed.PackageFamilyNames()].into_iter().flatten() {
        keys.extend((0..list.Size()?).filter_map(|i| list.GetAt(i).ok()).map(|k| k.to_string()));
    }
    Ok(keys)
}

/// `None` if the program does not name its version but is just as new.
fn update(package: &CatalogPackage) -> Result<Option<Update>, Error> {
    let installed = package.InstalledVersion()?;
    let detail = |field| {
        installed
            .GetMetadata(field)
            .map(|v| v.to_string())
            .unwrap_or_default()
    };
    let from = installed.Version()?.to_string();
    let keys = keys(&installed)?;
    let portable =
        detail(PackageVersionMetadataField::InstallerType).eq_ignore_ascii_case("portable");
    let location = detail(PackageVersionMetadataField::InstalledLocation);
    let name = package.Name()?.to_string();
    let to = package.DefaultInstallVersion()?.Version()?.to_string();
    let unknown_version = is_unknown(&from);
    if unknown_version && !location.is_empty() && is_there(&name, Path::new(&location), &to) {
        return Ok(None);
    }
    Ok(Some(Update {
        id: package.Id()?.to_string(),
        source: "winget".into(),
        name,
        to,
        scope: Scope::from_winget(&detail(PackageVersionMetadataField::InstalledScope)),
        unknown_version,
        location: Some(location).filter(|l| portable && !l.is_empty()),
        from,
        keys,
    }))
}

/// Those of these ids that winget has, in any order. Loads what the makers wrote about each.
pub fn entries<'a>(ids: impl IntoIterator<Item = &'a str>) -> Result<Vec<Entry>, Error> {
    let options: FindPackagesOptions = create(&FIND)?;
    for id in ids {
        options.Selectors()?.Append(&filter(
            PackageMatchField::Id,
            PackageFieldMatchOption::EqualsCaseInsensitive,
            id,
        )?)?;
    }
    let found = find(
        &connect(CompositeSearchBehavior::RemotePackagesFromAllCatalogs)?,
        &options,
    )?;
    each(&found, |p| Ok(entry(p).ok()))
}

/// The hand-picked apps in their own order, with what the list knows about them.
pub fn picked(index: Option<&Index>) -> Vec<Entry> {
    let known: HashMap<String, &Listed> =
        index.map(|i| i.part(0, i.len()).iter().map(|a| (a.id.to_lowercase(), a)).collect()).unwrap_or_default();
    let entry = |app: App| Entry {
        group: Some(app.group),
        publisher: None,
        version: known.get(&app.id.to_lowercase()).map(|a| a.version.clone()),
        installed: None,
        scope: None,
        id: app.id,
        name: app.name,
    };
    built_in().into_iter().map(entry).collect()
}

/// An app of the list. Whether it is installed has to be added.
pub fn listed(app: &Listed) -> Entry {
    Entry {
        id: app.id.clone(),
        name: app.name.clone(),
        group: None,
        publisher: app.id.split_once('.').map(|(maker, _)| maker.to_string()),
        version: Some(app.version.clone()),
        installed: None,
        scope: None,
    }
}

/// Asks winget itself, for when its list cannot be read. Slow, and at most 20 hits in no order.
pub fn search(query: &str) -> Result<Vec<Entry>, Error> {
    let query = query.trim();
    if query.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let options: FindPackagesOptions = create(&FIND)?;
    options.Selectors()?.Append(&filter(
        PackageMatchField::CatalogDefault,
        PackageFieldMatchOption::ContainsCaseInsensitive,
        query,
    )?)?;
    options.SetResultLimit(MOST_HITS)?;
    let found = find(
        &connect(CompositeSearchBehavior::RemotePackagesFromAllCatalogs)?,
        &options,
    )?;
    each(&found, |p| Ok(entry(p).ok()))
}

/// The same for the Store. Ids are those of the Store, without anything before them.
pub fn search_store(query: &str) -> Result<Vec<Entry>, Error> {
    let query = query.trim();
    if query.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let options: FindPackagesOptions = create(&FIND)?;
    options.Selectors()?.Append(&filter(
        PackageMatchField::CatalogDefault,
        PackageFieldMatchOption::ContainsCaseInsensitive,
        query,
    )?)?;
    options.SetResultLimit(MOST_HITS)?;
    let found = find(
        &connect_to(PredefinedPackageCatalog::MicrosoftStore, CompositeSearchBehavior::RemotePackagesFromAllCatalogs)?,
        &options,
    )?;
    each(&found, |p| Ok(entry(p).ok()))
}

/// Where winget has to look for this id, and what it is called there.
fn source_of(id: &str) -> (PredefinedPackageCatalog, &str) {
    match Manager::of(id) {
        Some((Manager::Store, name)) => (PredefinedPackageCatalog::MicrosoftStore, name),
        _ => (PredefinedPackageCatalog::OpenWindowsCatalog, id),
    }
}

/// Installed version and the newer one, if there is one.
pub fn look(id: &str) -> Result<(Option<String>, Option<String>), Error> {
    let (source, id) = source_of(id);
    let options: FindPackagesOptions = create(&FIND)?;
    options.Selectors()?.Append(&filter(
        PackageMatchField::Id,
        PackageFieldMatchOption::EqualsCaseInsensitive,
        id,
    )?)?;
    let found = find(
        &connect_to(source, CompositeSearchBehavior::RemotePackagesFromAllCatalogs)?,
        &options,
    )?;
    let Some(package) = found.first() else {
        return Ok((None, None));
    };
    let entry = entry(package)?;
    let newer = entry.installed.is_some() && package.IsUpdateAvailable()?;
    Ok((packaged(package).or(entry.installed), entry.version.filter(|_| newer)))
}

/// Only to find out what winget knows. Goes away again.
pub fn trace(id: &str) -> String {
    let (source, id) = source_of(id);
    let what = |filters: bool, option| -> Result<String, Error> {
        let options: FindPackagesOptions = create(&FIND)?;
        let one = filter(PackageMatchField::Id, option, id)?;
        if filters { options.Filters()?.Append(&one)? } else { options.Selectors()?.Append(&one)? }
        let found = find(&connect_to(source, CompositeSearchBehavior::RemotePackagesFromAllCatalogs)?, &options)?;
        let of = |v: windows_core::Result<PackageVersionInfo>| match v {
            Ok(v) => format!("{:?} {:?}", v.Version().map(|v| v.to_string()), v.PackageFamilyNames().and_then(|l| (0..l.Size()?).map(|i| l.GetAt(i).map(|f| f.to_string())).collect::<Result<Vec<_>, _>>())),
            Err(e) => format!("{e:?}"),
        };
        Ok(found.iter().map(|p| format!("[{:?} installed: {} | newest: {}]", p.Id(), of(p.InstalledVersion()), of(p.DefaultInstallVersion()))).collect::<Vec<_>>().join(", "))
    };
    let ways = [
        ("selector, any case", false, PackageFieldMatchOption::EqualsCaseInsensitive),
        ("selector, equal", false, PackageFieldMatchOption::Equals),
        ("filter, any case", true, PackageFieldMatchOption::EqualsCaseInsensitive),
        ("filter, equal", true, PackageFieldMatchOption::Equals),
    ];
    ways.map(|(name, filters, option)| match what(filters, option) {
        Ok(s) => format!("{name}: found {s}"),
        Err(e) => format!("{name}: error {e:?}"),
    }).join("\n  ")
}

/// The version Windows has of a packaged app. winget remembers what is installed and does not always hear that an app
/// has come or changed, so right after installing one from the Store it still says that it is not there.
fn packaged(package: &CatalogPackage) -> Option<String> {
    let version = package.InstalledVersion().or_else(|_| package.DefaultInstallVersion()).ok()?;
    let families = version.PackageFamilyNames().ok()?;
    (0..families.Size().ok()?).filter_map(|i| families.GetAt(i).ok()).find_map(|f| janitor_core::store::version(&f.to_string()))
}

/// What the vendor says about an app, in the language of Windows if there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub text: Option<String>,
    pub license: Option<String>,
    /// Only secure addresses.
    pub homepage: Option<String>,
}

pub fn about(id: &str) -> Result<Option<About>, Error> {
    let (source, id) = source_of(id);
    let options: FindPackagesOptions = create(&FIND)?;
    options.Selectors()?.Append(&filter(
        PackageMatchField::Id,
        PackageFieldMatchOption::EqualsCaseInsensitive,
        id,
    )?)?;
    let found = find(
        &connect_to(source, CompositeSearchBehavior::RemotePackagesFromAllCatalogs)?,
        &options,
    )?;
    let Some(package) = found.first() else {
        return Ok(None);
    };
    let data = package
        .DefaultInstallVersion()?
        .GetCatalogPackageMetadata()?;
    let text = |value: windows_core::Result<HSTRING>| {
        value
            .ok()
            .map(|t| t.to_string().trim().to_owned())
            .filter(|t| !t.is_empty())
    };
    let is_page = |a: &String| {
        a.starts_with("https://") && !a.contains(|c: char| c.is_whitespace() || c == '"')
    };
    Ok(Some(About {
        text: text(data.ShortDescription()).or_else(|| text(data.Description())),
        license: text(data.License()),
        homepage: text(data.PackageUrl())
            .or_else(|| text(data.PublisherUrl()))
            .filter(is_page),
    }))
}

fn entry(package: &CatalogPackage) -> Result<Entry, Error> {
    let newest = package.DefaultInstallVersion().ok();
    let text = |value: windows_core::Result<HSTRING>| {
        value.ok().map(|t| t.to_string()).filter(|t| !t.is_empty())
    };
    Ok(Entry {
        id: package.Id()?.to_string(),
        name: package.Name()?.to_string(),
        group: None,
        publisher: newest.as_ref().and_then(|v| text(v.Publisher())),
        version: newest.as_ref().and_then(|v| text(v.Version())),
        // An older winget does not know this question. Everything still works, Windows just asks more often.
        scope: Some(newest.as_ref().and_then(|v| scope(v).ok()).unwrap_or(Scope::Unknown)),
        // Not installed is an empty pointer, which arrives as an error.
        installed: package
            .InstalledVersion()
            .ok()
            .and_then(|v| text(v.Version())),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_of_the_store_is_looked_up_in_the_store() {
        assert_eq!(source_of("store:9NBLGGH4NNS1"), (PredefinedPackageCatalog::MicrosoftStore, "9NBLGGH4NNS1"));
        assert_eq!(source_of("Git.Git"), (PredefinedPackageCatalog::OpenWindowsCatalog, "Git.Git"));
    }

    #[test]
    fn only_what_winget_itself_would_install_for_the_whole_pc() {
        type On = PackageInstallerScope;
        type Rights = ElevationRequirement;
        for rights in [Rights::Unknown, Rights::ElevationRequired, Rights::ElevatesSelf] {
            assert_eq!(scope_of(On::System, rights), Scope::Machine);
            assert_eq!(scope_of(On::User, rights), Scope::Unknown);
            assert_eq!(scope_of(On::Unknown, rights), Scope::Unknown);
        }
        assert_eq!(scope_of(On::System, Rights::ElevationProhibited), Scope::Unknown);
    }
}
