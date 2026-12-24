//! Splits uninstall commands into the file and its arguments.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub file: String,
    pub arguments: String,
}

const EXTENSIONS: [&str; 4] = [".exe", ".com", ".bat", ".cmd"];

pub fn split(raw: &str) -> Option<Command> {
    let raw = raw.trim();
    let (file, arguments) = match raw.strip_prefix('"') {
        Some(rest) => rest.split_once('"').unwrap_or_else(|| split_unquoted(rest)),
        None => split_unquoted(raw),
    };
    let file = file.trim();
    (!file.is_empty()).then(|| Command { file: file.into(), arguments: arguments.trim().into() })
}

/// Many vendors forget the quotes. The file then ends at the first known extension.
fn split_unquoted(raw: &str) -> (&str, &str) {
    let lower = raw.to_ascii_lowercase();
    let end = (0..raw.len())
        .filter(|&i| EXTENSIONS.iter().any(|e| lower.as_bytes()[i..].starts_with(e.as_bytes())))
        .map(|i| i + 4)
        .find(|&end| matches!(raw.as_bytes().get(end), None | Some(b' ' | b',' | b'/' | b'?')))
        .or_else(|| raw.find(' '))
        .unwrap_or(raw.len());
    raw.split_at(end)
}

pub(crate) fn has_known_extension(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    EXTENSIONS.iter().any(|e| lower.ends_with(e))
}
