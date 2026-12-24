//! Looks at what happens around a run and that no program tells: Windows asks for permission, or
//! somebody else installs something. A question that only blinks in the taskbar must never go unseen.

use crate::removal::Runs;
use janitor_helper::client::note;
use janitor_removal::process::{in_front, others_install, processes, question, question_in, Question};
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, UserAttentionType};

const EVERY: Duration = Duration::from_millis(250);
/// Windows may refuse. More often would only flicker, and the page has a button for it.
const TRIES: u32 = 4;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outside {
    /// Windows waits for an answer.
    asks: Option<Asks>,
    /// Another winget has its turn, for example one that an earlier Janitor left behind.
    others: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Asks {
    /// The file Windows asks about, if it says so.
    file: Option<String>,
}

/// A single look can miss it. Without this the page would flicker and the person be called twice.
#[derive(Default)]
struct Held<T> {
    last: Option<T>,
    missed: u32,
}

impl<T: Clone> Held<T> {
    fn see(&mut self, now: Option<T>) -> Option<T> {
        self.missed = if now.is_some() { 0 } else { self.missed + 1 };
        if now.is_some() || self.missed > 2 {
            self.last = now;
        }
        self.last.clone()
    }
}

/// As long as this run goes on.
pub fn watch(app: &AppHandle, id: i64) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut told: Option<Outside> = None;
        // How often the question that is there may still be brought to the front.
        let mut tries: Option<u32> = None;
        let mut held = Held::default();
        while app.state::<Runs>().is_on(id) {
            let processes = processes();
            let question = question_in(&processes);
            let now = Outside {
                asks: held.see(question.as_ref().map(|q| Asks { file: q.file.clone() })),
                others: others_install(&processes, std::process::id()),
            };
            match &question {
                Some(question) => {
                    if tries.is_none() {
                        attention(&app, in_front());
                    }
                    let left = tries.get_or_insert(TRIES);
                    // Whoever looks at Janitor waits for this, also after coming back to it.
                    if !in_front() {
                        *left = TRIES;
                    } else if *left > 0 && question.has_window() {
                        *left -= 1;
                        show(question);
                    }
                }
                None if now.asks.is_none() => tries = None,
                None => {}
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

fn attention(app: &AppHandle, front: bool) {
    note(&format!("Windows asks, Janitor in front: {front}"));
    if let Some(window) = app.get_webview_window("main").filter(|_| !front) {
        let _ = window.request_user_attention(Some(UserAttentionType::Critical));
    }
}

fn show(question: &Question) -> bool {
    let shown = question.show();
    note(&format!("question of Windows brought to the front: {shown}"));
    shown
}

/// The button on the page. After a click on it Janitor is in front for sure.
#[tauri::command(async)]
pub fn show_question() -> Result<(), String> {
    // Answered in the meantime, then there is nothing left to show.
    question().is_none_or(|q| show(&q)).then_some(()).ok_or_else(|| "hidden".into())
}

#[cfg(test)]
mod tests {
    use super::Held;

    #[test]
    fn a_question_missed_once_is_still_there() {
        let mut held = Held::default();
        assert_eq!(held.see(None::<u8>), None);
        assert_eq!(held.see(Some(1)), Some(1));
        assert_eq!(held.see(None), Some(1));
        assert_eq!(held.see(Some(2)), Some(2));
        // Answered: after a moment it is gone, and stays gone.
        assert_eq!([held.see(None), held.see(None), held.see(None), held.see(None)], [Some(2), Some(2), None, None]);
    }
}
