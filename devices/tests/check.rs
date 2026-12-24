use janitor_devices::check::{devices, pages, Checked, Local, State};
use janitor_devices::installed::{Driver, Kind};
use janitor_devices::vendor::{amd_page, is_newer, read_amd, Latest};
use janitor_devices::windows_update::Offer;

fn driver(kind: Kind, name: &str, vendor: &str) -> Driver {
    Driver {
        kind,
        name: name.into(),
        vendor: vendor.into(),
        version: "32.0.1.2".into(),
        date: Some("2024-03-09".into()),
        hardware: vec![format!(r"PCI\{name}")],
        present: true,
    }
}

fn states(drivers: &[Driver], local: &Local, checked: Option<&Checked>) -> Vec<State> {
    devices(drivers, local, checked).into_iter().map(|d| d.state).collect()
}

#[test]
fn reads_the_pages_of_amd() {
    let gpu = read_amd(include_str!("data/gpu.html")).unwrap();
    assert_eq!(gpu, Latest { version: "26.12.1".into(), date: Some("2026-12-16".into()) });
    let chip = read_amd(include_str!("data/chip.html")).unwrap();
    assert_eq!(chip, Latest { version: "8.11.26.148".into(), date: Some("2026-12-03".into()) });
    assert_eq!(read_amd("<html>Access denied 26.12.1</html>"), None);
}

#[test]
fn finds_the_page_for_a_name() {
    let end = |name: &str| amd_page(name).map(|p| p.rsplit('/').next().unwrap().to_string());
    assert_eq!(end("AMD Radeon RX 9070 XT").as_deref(), Some("amd-radeon-rx-9070-xt.html"));
    assert_eq!(end("AMD Radeon RX 6600").as_deref(), Some("amd-radeon-rx-6600.html"));
    assert_eq!(end("ROG STRIX B650E-F GAMING").as_deref(), Some("b650.html"));
    assert_eq!(end("TUF GAMING B550M-PLUS").as_deref(), Some("b550.html"));
    for unknown in ["AMD Radeon(TM) Graphics", "AMD Radeon RX 7600M XT", "PRIME Z790-P"] {
        assert_eq!(end(unknown), None, "{unknown}");
    }
}

#[test]
fn compares_numbers_not_letters() {
    assert_eq!(is_newer("26.12.1", "26.9.2"), Some(true));
    assert_eq!(is_newer("26.12.1", "26.12.1.0"), Some(false));
    assert_eq!(is_newer("26.12.1", "unknown"), None);
}

#[test]
fn says_current_only_after_a_comparison() {
    let cards = [driver(Kind::Graphics, "AMD Radeon RX 9070 XT", "Advanced Micro Devices, Inc.")];
    let local = Local { adrenalin: Some("26.12.1".into()), ..Local::default() };
    let page = pages(&cards, &local).remove(0);
    let answer = |v: &str| Some(Latest { version: v.into(), date: None });
    let with = |latest| Checked::new("2026-12-23T20:00:00", vec![(page.clone(), latest)], None);
    assert_eq!(states(&cards, &local, None), [State::NotChecked]);
    assert_eq!(states(&cards, &local, Some(&with(None))), [State::CouldNotCheck]);
    assert_eq!(states(&cards, &local, Some(&with(answer("26.12.1")))), [State::Current]);
    assert_eq!(states(&cards, &local, Some(&with(answer("27.1.1")))), [State::New]);
}

#[test]
fn claims_nothing_for_intel_and_shows_a_lost_card() {
    let mut cards = [driver(Kind::Graphics, "Intel Arc B580", "Intel Corporation")];
    assert_eq!(states(&cards, &Local::default(), Some(&Checked::default())), [State::AskVendor]);
    cards[0].present = false;
    assert_eq!(states(&cards, &Local::default(), None), [State::NotFound]);
}

#[test]
fn an_older_offer_is_no_news() {
    let lan = [driver(Kind::Network, "LAN", "Realtek")];
    let offer = |date: &str| {
        let offer = Offer { hardware: r"pci\lan".into(), title: String::new(), date: date.into() };
        Checked::new("", vec![], Some(vec![offer]))
    };
    assert_eq!(states(&lan, &Local::default(), Some(&offer("2023-01-01"))), [State::NothingNewer]);
    assert_eq!(states(&lan, &Local::default(), Some(&offer("2026-01-01"))), [State::New]);
    assert_eq!(states(&lan, &Local::default(), Some(&Checked::default())), [State::CouldNotCheck]);
}

#[test]
#[ignore = "reads the devices of this PC and asks AMD"]
fn reads_this_pc() {
    let drivers = janitor_devices::installed::read();
    assert!(drivers.iter().any(|d| d.kind == Kind::Graphics));
    for d in &drivers {
        println!("{:?} {} {} {:?} present={}", d.kind, d.name, d.version, d.date, d.present);
    }
    for page in pages(&drivers, &Local::default()) {
        println!("{:?}", janitor_devices::vendor::ask_amd(&page));
    }
}

#[test]
#[ignore = "asks Windows Update, takes about half a minute"]
fn asks_windows_update() {
    let start = std::time::Instant::now();
    println!("{:?} {:?}", janitor_devices::windows_update::offers().unwrap(), start.elapsed());
}
