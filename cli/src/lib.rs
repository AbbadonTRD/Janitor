//! Compares our list with an export of Bulk Crap Uninstaller.

use janitor_core::model::{Program, Root};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The fields we need from `BCU-console export /F=json`.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Exported {
    registry_key_name: Option<String>,
    registry_path: Option<String>,
    display_name: Option<String>,
    display_version: Option<String>,
    #[serde(default)]
    estimated_size_kb: f64,
    install_date: Option<String>,
    #[serde(default)]
    system_component: bool,
    #[serde(default)]
    is_update: bool,
    parent_key_name: Option<String>,
    #[serde(default)]
    is_registered: bool,
}

impl Exported {
    fn id(&self) -> Option<String> {
        let path = self.registry_path.as_ref()?.to_lowercase();
        let root = match path {
            p if p.starts_with("hkey_current_user") => Root::Hkcu,
            p if p.contains(r"\wow6432node\") => Root::Hklm32,
            _ => Root::Hklm64,
        };
        Some(format!("{}:{}", root.as_str(), self.registry_key_name.as_ref()?).to_lowercase())
    }

    fn listed(&self) -> Listed {
        Listed { id: self.id().unwrap_or_default(), name: self.display_name.clone().unwrap_or_default() }
    }
}

#[derive(Debug, Serialize)]
pub struct Listed {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct Difference {
    pub id: String,
    pub name: String,
    pub field: &'static str,
    pub ours: String,
    pub bcu: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub only_ours: Vec<Listed>,
    pub only_bcu: Vec<Listed>,
    /// Folders and other finds of BCU that have no entry in Windows.
    pub without_registry: Vec<Listed>,
    pub store: Vec<Listed>,
    pub different: Vec<Difference>,
}

pub fn compare(ours: &[Program], export: &str) -> Result<Report, serde_json::Error> {
    let export: Vec<Exported> = serde_json::from_str(export.trim_start_matches('\u{feff}'))?;
    let (registered, others): (Vec<_>, Vec<_>) =
        export.into_iter().partition(|e| e.is_registered && e.id().is_some());
    let visible = |e: &Exported| {
        !e.system_component && !e.is_update && e.parent_key_name.as_deref().unwrap_or("").is_empty()
    };
    let mut theirs: HashMap<String, Exported> =
        registered.into_iter().filter(visible).filter_map(|e| Some((e.id()?, e))).collect();

    let mut report =
        Report { without_registry: others.iter().map(Exported::listed).collect(), ..Default::default() };
    for program in ours {
        let id = program.id.to_string();
        let listed = Listed { id: id.clone(), name: program.name.clone() };
        if program.id.root == Root::Store {
            report.store.push(listed);
        } else if let Some(entry) = theirs.remove(&id.to_lowercase()) {
            report.different.extend(differences(program, &entry));
        } else {
            report.only_ours.push(listed);
        }
    }
    report.only_bcu = theirs.values().map(Exported::listed).collect();
    report.only_bcu.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(report)
}

fn differences(ours: &Program, bcu: &Exported) -> Vec<Difference> {
    let text = |t: &Option<String>| t.clone().unwrap_or_default().trim().to_string();
    let size = ours.size_kb.unwrap_or(0) as f64;
    let mut pairs = vec![
        ("name", ours.name.clone(), text(&bcu.display_name)),
        ("version", text(&ours.version), text(&bcu.display_version)),
        ("installed", text(&ours.installed), text(&bcu.install_date)),
    ];
    // Both round differently.
    if (size - bcu.estimated_size_kb).abs() > size.max(bcu.estimated_size_kb) / 100.0 {
        pairs.push(("size", size.to_string(), bcu.estimated_size_kb.to_string()));
    }
    pairs
        .into_iter()
        .filter(|(_, ours, bcu)| ours != bcu)
        .map(|(field, a, b)| Difference { id: ours.id.to_string(), name: ours.name.clone(), field, ours: a, bcu: b })
        .collect()
}
