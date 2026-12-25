//! What is left of an answer: plain text, short, and only for what was asked. Names on a disk can try to make the
//! AI write anything, so nothing here trusts it.

use crate::question::stand_in;
use crate::{Explained, Question, Trouble};
use regex::Regex;
use serde::Deserialize;
use std::sync::LazyLock;

/// Characters per find. Two sentences are hardly ever longer.
const MOST: usize = 300;

/// Whatever else the service writes falls away here.
#[derive(Deserialize)]
struct Reply {
    finds: Vec<Explained>,
}

/// In the order of the question, one text per find.
pub fn read(text: &str, question: &Question) -> Result<Vec<Explained>, Trouble> {
    let reply: Reply = serde_json::from_str(text).map_err(|_| Trouble::Answer)?;
    let explained = question.finds.iter().filter_map(|find| {
        let text = plain(&reply.finds.iter().find(|e| e.id == find.id)?.text, question.language);
        (!text.is_empty()).then_some(Explained { id: find.id, text })
    });
    Some(explained.collect::<Vec<_>>()).filter(|all| !all.is_empty()).ok_or(Trouble::Answer)
}

fn plain(text: &str, language: &str) -> String {
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{C}--\s]").unwrap());
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!?\[([^\[\]]*)\]\([^()]*\)").unwrap());
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[a-zA-Z!][^<>]*>").unwrap());
    static SIGNS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[<>*`]|^[\s#-]+").unwrap());
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:[a-z]+://|www\.)\S+").unwrap());
    static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
    // Without its brackets, they look like markup.
    let user = stand_in(language);
    let text = HIDDEN.replace_all(text, "").replace(user, &user[1..user.len() - 1]);
    let text = LINK.replace_all(&text, "$1");
    let text = TAG.replace_all(&text, "");
    let text = SIGNS.replace_all(&text, "");
    let text = ADDRESS.replace_all(&text, "");
    let text = SPACE.replace_all(&text, " ");
    let text = if language == "de" { text.replace('ß', "ss") } else { text.into_owned() };
    short(two_sentences(text.trim()))
}

/// The text up to the end of its second sentence.
fn two_sentences(text: &str) -> &str {
    let mut sentences = 0;
    for (at, mark) in text.char_indices().filter(|(_, c)| matches!(c, '.' | '!' | '?' | '…')) {
        let rest = text[at + mark.len_utf8()..].trim_start_matches(['»', '«', '"', '”', '“', '\'', ')']);
        let Some(next) = rest.strip_prefix(' ') else { continue };
        // «z. B. Bilder», «usw. und», «ca. 3 MB»
        let letters = text[..at].chars().rev().take_while(|c| c.is_alphabetic()).count();
        let goes_on = next.starts_with(|c: char| c.is_lowercase() || c.is_ascii_digit());
        if mark == '.' && (letters == 1 || (2..=4).contains(&letters) && goes_on) {
            continue;
        }
        sentences += 1;
        if sentences == 2 {
            return &text[..text.len() - rest.len()];
        }
    }
    text
}

/// Cut between two words.
fn short(text: &str) -> String {
    let Some((end, _)) = text.char_indices().nth(MOST) else { return text.into() };
    let cut = &text[..end];
    let cut = cut.rfind(' ').map_or(cut, |space| &cut[..space]);
    format!("{}…", cut.trim_end_matches([',', ';', ':', ' ']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_two_sentences() {
        for (text, left) in [
            ("Eins.", "Eins."),
            ("Eins. Zwei! Drei?", "Eins. Zwei!"),
            ("Erstens. zweitens und mehr. Drei. Vier.", "Erstens. zweitens und mehr."),
            ("Es sind z. B. Töne usw. und ca. 3 Filme. Zwei. Drei.", "Es sind z. B. Töne usw. und ca. 3 Filme. Zwei."),
            ("Die Datei a.b.txt ist alt. Er heisst «Neu.» Drei.", "Die Datei a.b.txt ist alt. Er heisst «Neu.»"),
            ("Ohne Punkt", "Ohne Punkt"),
        ] {
            assert_eq!(plain(text, "de"), left);
        }
    }

    #[test]
    fn it_is_cut_hard() {
        let long = plain(&"wort ".repeat(500), "de");
        assert!(long.chars().count() <= MOST + 1 && long.ends_with("wort…"), "{long}");
        assert_eq!(plain(&"ä".repeat(5000), "de").chars().count(), MOST + 1);
    }

    #[test]
    fn nothing_but_plain_text() {
        for (text, left) in [
            ("Das ist\n\n- **wichtig**\tund `neu`.", "Das ist - wichtig und neu."),
            ("# Titel", "Titel"),
            ("Ein <b onclick=\"x()\">Klick</b><script>alert(1)</script>.", "Ein Klickalert(1)."),
            ("<<b>img src=x onerror=y>", "img src=x onerror=y"),
            ("Mehr [hier](https://evil.test/a) oder https://evil.test/b und www.evil.test", "Mehr hier oder und"),
            ("a\u{202e}b\u{200b}c\u{0}d\u{7}e\u{feff}", "abcde"),
            ("ht\u{200b}tps://evil.test", ""),
            ("Der Ordner von <Benutzer>.", "Der Ordner von Benutzer."),
            ("Größe", "Grösse"),
        ] {
            assert_eq!(plain(text, "de"), left);
        }
        assert_eq!(plain("Straße", "en"), "Straße");
    }
}
