//! What the vendors say themselves. Only AMD answers automatic questions, so nothing is claimed for the others.

use janitor_core::http;
use regex::Regex;

const AMD: &str = "https://www.amd.com/en/support/downloads/drivers.html";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Latest {
    pub version: String,
    pub date: Option<String>,
}

/// The page of a graphics card or a mainboard, if it is one we know.
pub fn amd_page(name: &str) -> Option<String> {
    let card = Regex::new(r"(?i)\bRadeon(?:\(TM\)|™)? RX ([5-9])(\d{3})( XTX| XT| GRE)?$").expect("tested");
    if let Some(found) = card.captures(name.trim()) {
        let series = &found[1];
        let model = format!("{series}{}{}", &found[2], found.get(3).map_or("", |m| m.as_str()));
        let model = model.to_lowercase().replace(' ', "-");
        return Some(format!("{AMD}/graphics/radeon-rx/radeon-rx-{series}000-series/amd-radeon-rx-{model}.html"));
    }
    // All boards of one socket share one package.
    let is = |pattern| Regex::new(pattern).expect("tested").is_match(name);
    if is(r"(?i)\b(X870|B850|B840|X670|B650|A620)(E|M|I)*\b") {
        return Some(format!("{AMD}/chipsets/am5/b650.html"));
    }
    is(r"(?i)\b(X570|B550|A520|X470|B450|X370|B350|A320)(E|M|I|S)*\b").then(|| format!("{AMD}/chipsets/am4/b550.html"))
}

/// The recommended version. `None` if the page looks different than expected.
pub fn read_amd(html: &str) -> Option<Latest> {
    let field = |part: &str, name: &str| {
        let pattern = format!(r"(?s)<strong>\s*{name}\s*</strong>\s*<p>\s*([^<]+?)\s*</p>");
        Regex::new(&pattern).expect("tested").captures(part).map(|c| c[1].to_string())
    };
    let version = Regex::new(r"\d+(\.\d+){2,3}").expect("tested");
    let wanted = ["<h4>AMD Software: Adrenalin Edition</h4>", "<h4>AMD Chipset Drivers</h4>"];
    let part = html.split("driver-download-details").find(|p| wanted.iter().any(|w| p.contains(w)))?;
    let number = field(part, "Revision Number")?;
    let day = Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("tested");
    Some(Latest {
        version: version.find(&number)?.as_str().into(),
        date: field(part, "Release Date").filter(|d| day.is_match(d)),
    })
}

pub fn ask_amd(page: &str) -> Option<Latest> {
    let answer = http::request(page, &[], None, 30).ok().filter(|a| a.status == 200)?;
    read_amd(&String::from_utf8_lossy(&answer.body))
}

/// Compares number by number: 26.9.1 is older than 26.12.1.
pub fn is_newer(new: &str, old: &str) -> Option<bool> {
    let numbers = |v: &str| v.split('.').map(|n| n.trim().parse::<u64>().ok()).collect::<Option<Vec<_>>>();
    let (mut new, mut old) = (numbers(new)?, numbers(old)?);
    let length = new.len().max(old.len());
    new.resize(length, 0);
    old.resize(length, 0);
    Some(new > old)
}
