//! Pattern: Sanitizer – a text of a project becomes a text that is safe to show: no control or direction characters.

/// `true` for characters that must never reach a screen or a log from a project's text: controls, the zero-width and
/// direction marks (U+200B..U+200F), the embedding and isolate controls (U+202A..U+202E, U+2066..U+2069), the Arabic
/// letter mark (U+061C) and the byte order mark (U+FEFF).
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{061C}' | '\u{FEFF}')
}

/// The text without hidden characters, cut at `limit` bytes (on a character edge); a cut is marked with an ellipsis.
pub(crate) fn clean(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for c in text.chars().filter(|c| !hidden(*c)) {
        if out.len() + c.len_utf8() > limit {
            out.push('\u{2026}');
            break;
        }
        out.push(c);
    }
    out
}

/// A crate name: 1..=64 characters of `[A-Za-z0-9_-]`.
pub(crate) fn is_crate_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// A relative path made of plain segments (`a/b/Cargo.toml`): no `.` or `..`, no root, no backslash, no hidden character.
pub(crate) fn is_plain_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.chars().all(|c| !hidden(c))
        && path
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}
