//! The check of the name of a source file: its name and extensions are camelCase, kebab-case or
//! snake_case, or the name equals what the file exports.
//!
//! shortcut: the exports are read from the text of the file, so an `export` inside a string or
//! comment can excuse a name; the rule then reports less, never more.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};

fn is_camel(word: &str) -> bool {
    let mut chars = word.chars().peekable();
    let Some(first) = chars.next() else { return false };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    let mut previous_upper = false;
    for ch in chars {
        let upper = ch.is_ascii_uppercase();
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || upper) || (upper && previous_upper) {
            return false;
        }
        previous_upper = upper;
    }
    !previous_upper
}

fn is_separated(word: &str, separator: char) -> bool {
    word.split(separator).all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

fn is_allowed_case(word: &str) -> bool {
    is_camel(word) || is_separated(word, '-') || is_separated(word, '_')
}

/// The words after `export`, `export default` and the declaration keywords, and the names of an
/// `export { a, b as c }` list.
fn exported_names(source: &str) -> Vec<String> {
    const DECLARATIONS: [&str; 9] = ["function", "class", "const", "let", "var", "enum", "interface", "type", "namespace"];
    const MODIFIERS: [&str; 4] = ["default", "declare", "abstract", "async"];
    let mut names = Vec::new();
    for (at, _) in source.match_indices("export") {
        let after = &source[at + "export".len()..];
        let before_ok = source[..at].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$'));
        if !before_ok || !after.starts_with(|c: char| c.is_whitespace() || c == '{') {
            continue;
        }
        let rest = after.trim_start();
        if let Some(list) = rest.strip_prefix('{') {
            let inside = list.split('}').next().unwrap_or_default();
            names.extend(inside.split(',').filter_map(|item| item.rsplit(" as ").next()).map(|n| n.trim().to_owned()));
            continue;
        }
        let mut words = rest.split(|c: char| c.is_whitespace() || c == '*' || c == '(' || c == '<').filter(|w| !w.is_empty());
        let mut word = words.next();
        while word.is_some_and(|w| MODIFIERS.contains(&w)) {
            word = words.next();
        }
        if word.is_some_and(|w| DECLARATIONS.contains(&w)) {
            names.extend(words.next().map(|name| name.trim_end_matches([':', '=', '{', ';']).to_owned()));
        }
    }
    names
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Whether the name part and every extension of `file` follow the convention.
fn follows(file: &str, source: &str) -> bool {
    let trimmed = file.trim_start_matches(['.', '+', '$']);
    let (name, extensions) = trimmed.split_once('.').unwrap_or((trimmed, ""));
    let core = name.trim_matches('_');
    if core.is_empty() || name.contains(['[', '(']) {
        return true;
    }
    let name_fits = is_allowed_case(core) || exported_names(source).iter().any(|export| export == core);
    name_fits && extensions.split('.').filter(|part| !part.is_empty()).all(is_allowed_case)
}

/// A source file whose name breaks the convention, reported at the start of the file.
#[must_use]
pub fn filenaming_convention(_root: &SyntaxNode, unit: &SourceUnit) -> Vec<Span> {
    // A Vue component is named as the component it defines, in PascalCase by the style guide.
    if unit.path().to_ascii_lowercase().ends_with(".vue") || follows(file_name(unit.path()), unit.text()) {
        return Vec::new();
    }
    Span::new(1, 1, 1, 1, 0, 0).ok().into_iter().collect()
}
