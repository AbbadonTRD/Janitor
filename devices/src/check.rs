//! Puts both together: what is installed and what there is.

use crate::installed::{Driver, Kind};
use crate::vendor::{amd_page, is_newer, Latest};
use crate::windows_update::Offer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Current,
    New,
    NothingNewer,
    /// Windows does not see the card right now.
    NotFound,
    CouldNotCheck,
    /// Only the program of the vendor knows.
    AskVendor,
    NotChecked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Opens {
    Adrenalin,
    AmdInstallManager,
    Intel,
    Nvidia,
    WindowsUpdate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub date: Option<String>,
    pub state: State,
    /// A version, or a date where Windows Update offers something.
    pub latest: Option<String>,
    /// When the vendor or Windows Update was asked.
    pub checked: Option<String>,
    pub opens: Opens,
}

/// Versions the vendor programs write down for themselves.
#[derive(Debug, Clone, Default)]
pub struct Local {
    pub adrenalin: Option<String>,
    pub chipset: Option<String>,
    pub board: Option<String>,
}

/// Kept for a day. A missing page means that nobody asked, `None` that there was no usable answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Checked {
    pub at: String,
    pub pages: BTreeMap<String, Option<String>>,
    /// Hardware id and date.
    pub offers: Option<Vec<(String, String)>>,
}

impl Checked {
    pub fn new(at: &str, pages: Vec<(String, Option<Latest>)>, offers: Option<Vec<Offer>>) -> Self {
        Self {
            at: at.into(),
            pages: pages.into_iter().map(|(page, latest)| (page, latest.map(|l| l.version))).collect(),
            offers: offers.map(|all| all.into_iter().map(|o| (o.hardware, o.date)).collect()),
        }
    }
}

/// Which pages have to be asked for these devices.
pub fn pages(drivers: &[Driver], local: &Local) -> Vec<String> {
    let cards = drivers.iter().filter(|d| d.kind == Kind::Graphics).filter_map(|d| amd_page(&d.name));
    let board = local.chipset.as_ref().and(local.board.as_ref()).and_then(|b| amd_page(b));
    let mut pages: Vec<String> = cards.chain(board).collect();
    pages.sort();
    pages.dedup();
    pages
}

pub fn devices(drivers: &[Driver], local: &Local, checked: Option<&Checked>) -> Vec<Device> {
    let mut list: Vec<Device> = drivers.iter().map(|d| device(d, drivers, local, checked)).collect();
    if let (Some(version), Some(board)) = (&local.chipset, &local.board) {
        let (state, latest) = compare(amd_page(board).as_deref(), version, checked);
        list.push(Device {
            id: "chipset".into(),
            kind: Kind::Chipset,
            name: board.clone(),
            vendor: "AMD".into(),
            version: version.clone(),
            date: None,
            state,
            latest,
            checked: checked.map(|c| c.at.clone()),
            opens: Opens::AmdInstallManager,
        });
    }
    list.sort_by_key(|d| (d.kind, d.state == State::NotFound));
    list
}

fn device(d: &Driver, all: &[Driver], local: &Local, checked: Option<&Checked>) -> Device {
    let vendor = d.vendor.to_lowercase();
    let graphics = d.kind == Kind::Graphics;
    let amd = graphics && (vendor.contains("advanced micro") || vendor.starts_with("amd"));
    let mut version = d.version.clone();
    let (mut state, latest, opens) = if amd {
        // The graphics inside the processor runs with the same Adrenalin as the card.
        let page = amd_page(&d.name).or_else(|| all.iter().find_map(|d| amd_page(&d.name)));
        let (state, latest) = match &local.adrenalin {
            Some(own) => {
                version.clone_from(own);
                compare(page.as_deref(), own, checked)
            }
            None => (State::AskVendor, None),
        };
        (state, latest, Opens::Adrenalin)
    } else if graphics && vendor.contains("intel") {
        (State::AskVendor, None, Opens::Intel)
    } else if graphics && vendor.contains("nvidia") {
        (State::AskVendor, None, Opens::Nvidia)
    } else {
        let (state, latest) = offered(d, checked);
        (state, latest, Opens::WindowsUpdate)
    };
    if !d.present {
        state = State::NotFound;
    }
    Device {
        id: d.hardware.first().cloned().unwrap_or_else(|| d.name.clone()),
        kind: d.kind,
        name: d.name.clone(),
        vendor: d.vendor.clone(),
        version,
        date: d.date.clone(),
        state,
        latest,
        checked: checked.map(|c| c.at.clone()).filter(|_| !matches!(state, State::AskVendor | State::NotFound)),
        opens,
    }
}

/// Never says that something is up to date without a comparison that worked.
fn compare(page: Option<&str>, version: &str, checked: Option<&Checked>) -> (State, Option<String>) {
    let Some(page) = page else { return (State::AskVendor, None) };
    let Some(answer) = checked.and_then(|c| c.pages.get(page)) else { return (State::NotChecked, None) };
    let Some(latest) = answer else { return (State::CouldNotCheck, None) };
    match is_newer(latest, version) {
        Some(true) => (State::New, Some(latest.clone())),
        Some(false) => (State::Current, None),
        None => (State::CouldNotCheck, None),
    }
}

fn offered(d: &Driver, checked: Option<&Checked>) -> (State, Option<String>) {
    let Some(checked) = checked else { return (State::NotChecked, None) };
    let Some(offers) = &checked.offers else { return (State::CouldNotCheck, None) };
    // Windows Update sometimes offers drivers that are older than the installed one.
    let fits = |(id, date): &&(String, String)| {
        d.hardware.iter().any(|h| h.eq_ignore_ascii_case(id)) && d.date.as_ref().is_none_or(|own| date > own)
    };
    match offers.iter().filter(fits).map(|(_, date)| date).max() {
        Some(date) => (State::New, Some(date.clone())),
        None => (State::NothingNewer, None),
    }
}
