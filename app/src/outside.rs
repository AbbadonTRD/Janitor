//! Looks at what happens around a run and that no program tells: Windows asks for permission, or
//! somebody else installs something. A question that only blinks in the taskbar must never go unseen.

use crate::removal::Runs;
use janitor_removal::process::{others_install, processes, question_in};
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, UserAttentionType};

const EVERY: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outside {
    /// Windows waits for an answer.
    asks: Option<Asks>,
    /// Another winget has its turn, for example one that an earlier Janitor left behind.
    others: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asks {
    /// The file Windows asks about, if it says so.
    file: Option<String>,
}

/// As long as this run goes on.
pub fn watch(app: &AppHandle, id: i64) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut told: Option<Outside> = None;
        while app.state::<Runs>().is_on(id) {
            let processes = processes();
            let question = question_in(&processes);
            let now = Outside {
                asks: question.as_ref().map(|q| Asks { file: q.file.clone() }),
                others: others_install(&processes, std::process::id()),
            };
            if let Some(question) = question.filter(|_| told.as_ref().is_none_or(|t| t.asks.is_none())) {
                let window = app.get_webview_window("main");
                if window.as_ref().is_some_and(|w| w.is_focused().unwrap_or(false)) {
                    // Whoever looks at Janitor waits for this. Windows may refuse, so the page says where it is.
                    question.show();
                } else if let Some(window) = window {
                    let _ = window.request_user_attention(Some(UserAttentionType::Critical));
                }
            }
            if told.as_ref() != Some(&now) {
                let _ = app.emit("outside", &now);
                told = Some(now);
            }
            std::thread::sleep(EVERY);
        }
        // The one of the next run tells its own.
        if !app.state::<Runs>().going_on() {
            let _ = app.emit("outside", Outside::default());
        }
    });
}
