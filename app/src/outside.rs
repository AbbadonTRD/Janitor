//! Looks at what happens around a run and that no program tells: Windows asks for permission, or
//! somebody else installs something. A question that only blinks in the taskbar must never go unseen.

use crate::removal::Runs;
use janitor_helper::client::note;
use janitor_removal::process::{in_front, keep_on_top, others_install, processes, question, question_in, Question};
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

/// After the answer Windows puts some other window on top. Whoever was in Janitor wants to stay there.
#[derive(Default)]
struct Place {
    /// Janitor was in front right before the question or while it was there.
    ours: bool,
    asked: bool,
    /// Looks after the answer in which it may still come back.
    left: u32,
    /// Looks after the answer in which the same question may show up again, because a look missed it.
    recent: u32,
}

impl Place {
    /// Whether Janitor has to come back to the front now.
    fn see(&mut self, asks: bool, front: bool) -> bool {
        if asks {
            self.asked = true;
            self.ours |= front || self.recent > 0;
            self.recent = 0;
            return false;
        }
        if std::mem::take(&mut self.asked) && self.ours {
            (self.left, self.recent) = (3, 3);
        } else {
            self.recent = self.recent.saturating_sub(1);
        }
        self.ours = front;
        let back = self.left > 0 && !front;
        self.left = if back { 0 } else { self.left.saturating_sub(1) };
        back
    }
}

/// As long as this run goes on.
pub fn watch(app: &AppHandle, id: i64) {
    let app = app.clone();
    // The question can be there before the first look.
    let mut place = Place { ours: in_front(), ..Default::default() };
    std::thread::spawn(move || {
        let mut told: Option<Outside> = None;
        // How often the question that is there may still be brought to the front.
        let mut tries: Option<u32> = None;
        let mut held = Held::default();
        while app.state::<Runs>().is_on(id) {
            let processes = processes();
            let question = question_in(&processes);
            if place.see(question.is_some(), in_front()) {
                stay(&app);
            }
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
        // A no ends the run at once.
        if place.asked && question().is_none() && place.see(false, in_front()) {
            stay(&app);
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

fn stay(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main").and_then(|w| w.hwnd().ok()) {
        let front = keep_on_top(window.0 as isize);
        note(&format!("Janitor back in front after the answer: {front}"));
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
    use super::{Held, Place};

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

    #[test]
    fn janitor_comes_back_once_when_it_was_in_front_of_the_question() {
        let mut place = Place::default();
        // In front, then the question covers it, then something else is on top.
        let looks = [(false, true), (true, false), (true, false), (false, false), (false, false)];
        assert_eq!(looks.map(|(asks, front)| place.see(asks, front)), [false, false, false, true, false]);
        // It comes to the front only while Windows asks.
        let looks = [(false, false), (true, false), (true, true), (true, false), (false, false)];
        assert_eq!(looks.map(|(asks, front)| place.see(asks, front)), [false, false, false, false, true]);
    }

    #[test]
    fn a_question_missed_once_does_not_use_up_the_way_back() {
        let mut place = Place::default();
        let looks = [(false, true), (true, false), (false, false), (true, false), (true, false), (false, false)];
        assert_eq!(looks.map(|(asks, front)| place.see(asks, front)), [false, false, true, false, false, true]);
    }

    #[test]
    fn janitor_does_not_push_in_front_of_other_work() {
        let mut place = Place::default();
        // The person works somewhere else the whole time.
        let looks = [(false, false), (true, false), (false, false), (false, false)];
        assert_eq!(looks.map(|(asks, front)| place.see(asks, front)), [false; 4]);
        // Still in front after the answer, and left on purpose a while later.
        let looks = [(false, true), (true, false), (false, true), (false, true), (false, true), (false, false)];
        assert_eq!(looks.map(|(asks, front)| place.see(asks, front)), [false; 6]);
    }
}
