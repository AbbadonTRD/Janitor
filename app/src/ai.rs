//! The own AI of the person: which one, and its key. It only explains, everything else stays with the person.

use janitor_ai::{Explained, Question, Service, Trouble};
use janitor_core::storage::Settings;

/// Asks the chosen AI. Waits up to a minute, so never on the thread of the window.
pub fn explain(settings: &Settings, question: &Question) -> Result<Vec<Explained>, Trouble> {
    let choice = settings.ai.as_ref().ok_or(Trouble::Off)?;
    janitor_ai::ask(choice.service, choice.model.as_deref(), question)
}

/// What Ollama has on this PC.
#[tauri::command(async)]
pub fn ai_models() -> Result<Vec<String>, Trouble> {
    janitor_ai::models()
}

/// Only whether there is one. The key itself never goes back to the page.
#[tauri::command(async)]
pub fn ai_has_key(service: Service) -> bool {
    janitor_ai::has_key(service)
}

#[tauri::command(async)]
pub fn ai_save_key(service: Service, key: String) -> Result<(), String> {
    janitor_ai::save_key(service, &key).map_err(|_| "key".into())
}

#[tauri::command(async)]
pub fn ai_delete_key(service: Service) -> Result<(), String> {
    janitor_ai::delete_key(service).map_err(|_| "key".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use janitor_ai::Find;
    use janitor_core::storage::AiChoice;

    #[test]
    fn nothing_is_asked_while_it_is_off() {
        let finds = [Find { id: 1, kind: "folder".into(), path: r"C:\x".into(), kb: 1, files: vec![] }];
        let question = Question { program: "Sample", finds: &finds, language: "de" };
        assert_eq!(explain(&Settings::default(), &question), Err(Trouble::Off));
    }

    /// Without finds, so that no service hears of this test.
    #[test]
    fn the_chosen_one_is_asked() {
        let choice = AiChoice { service: Service::Claude, model: None };
        let settings = Settings { ai: Some(choice), ..Settings::default() };
        assert_eq!(explain(&settings, &Question { program: "Sample", finds: &[], language: "de" }), Ok(vec![]));
    }
}
