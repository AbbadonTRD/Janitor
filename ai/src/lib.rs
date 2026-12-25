//! Asks the own AI of the person what unclear leftovers are. An answer is only ever text for a find that was
//! asked about. It decides nothing, and there is no way for it to select something.

mod answer;
mod key;
mod line;
mod question;
#[cfg(test)]
mod tests;

pub use janitor_core::storage::AiService as Service;
pub use key::{delete_key, has_key, save_key, KeyError};

use line::Line;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Something a removed program left behind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Find {
    pub id: u32,
    /// `folder`, `file`, `key`, `autostart` or `shortcut`.
    pub kind: String,
    pub path: String,
    pub kb: u64,
    /// Only their names. What is in them is never read for this.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Question<'a> {
    pub program: &'a str,
    pub finds: &'a [Find],
    /// `de`, `en`, `fr` or `it`.
    pub language: &'a str,
}

/// At most two plain sentences about one find.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explained {
    pub id: u32,
    pub text: String,
}

/// Why there is no answer. A code for the page, it never carries a key or what the service wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Trouble {
    /// No AI is chosen.
    Off,
    NoKey,
    WrongKey,
    NoCredit,
    /// Too many requests, or the service has a problem of its own.
    Busy,
    Offline,
    /// Ollama does not answer on this PC.
    NotRunning,
    /// Ollama has none, or the chosen one is gone.
    NoModel,
    Time,
    /// The answer could not be read.
    Answer,
}

/// Asks about all finds at once, in one minute at most, Ollama in five. A find the service left out is missing in the answer.
/// `model` is only needed for Ollama, `None` takes the first one that is installed.
pub fn ask(service: Service, model: Option<&str>, question: &Question) -> Result<Vec<Explained>, Trouble> {
    if question.finds.is_empty() {
        return Ok(vec![]);
    }
    Line::new(service, key::read(service)).ask(model, question, &question::account())
}

/// The models of Ollama that run on this PC, the newest first. The page waits for this, so it gives up soon.
pub fn models() -> Result<Vec<String>, Trouble> {
    Line { limit: Duration::from_secs(10), ..Line::new(Service::Ollama, None) }.models()
}
