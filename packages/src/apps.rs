//! The hand-picked apps. Descriptions belong to the interface.

use regex::{Regex, RegexBuilder};
use serde::Deserialize;

pub struct App {
    pub id: String,
    pub name: String,
    pub group: String,
    /// Recognizes it in the program list, for when winget does not.
    pub matches: Regex,
}

pub fn built_in() -> Vec<App> {
    #[derive(Deserialize)]
    struct File {
        apps: Vec<Text>,
    }
    #[derive(Deserialize)]
    struct Text {
        id: String,
        name: String,
        group: String,
        #[serde(rename = "match")]
        matches: String,
    }
    let file: File = serde_json::from_str(include_str!("../../rules/apps.json"))
        .expect("the built-in apps are tested");
    file.apps
        .into_iter()
        .map(|a| App {
            matches: RegexBuilder::new(&a.matches)
                .case_insensitive(true)
                .build()
                .expect("the built-in apps are tested"),
            id: a.id,
            name: a.name,
            group: a.group,
        })
        .collect()
}
