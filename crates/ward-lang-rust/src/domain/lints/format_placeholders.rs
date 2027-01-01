//! The inline placeholders of a string literal, read as `format!` would read the literal.

/// A placeholder `{name}` or `{name:spec}` as the literal writes it, with the names it captures.
pub(super) struct Placeholder {
    pub text: String,
    pub names: Vec<String>,
}

/// The placeholders of the literal written as `source`, quotes and escapes included. `None` when `format!` would not
/// take the text with inline names alone: a brace group that is no named placeholder, a lone brace, or a brace that
/// follows `$` or an escape of a regular expression.
pub(super) fn placeholders(source: &str) -> Option<Vec<Placeholder>> {
    let raw = source.starts_with('r');
    let body = &source[source.find('"')? + 1..source.rfind('"')?];
    let mut chars = body.chars().peekable();
    let mut found = Vec::new();
    let mut foreign = false;
    while let Some(current) = chars.next() {
        let after_foreign = std::mem::replace(&mut foreign, current == '$');
        match current {
            '\\' => foreign = escape(&mut chars, raw),
            '{' if chars.next_if_eq(&'{').is_some() => {}
            '{' if after_foreign => return None,
            '{' => found.push(placeholder(&mut chars)?),
            '}' => {
                chars.next_if_eq(&'}')?;
            }
            _ => {}
        }
    }
    Some(found)
}

/// Reads what follows a backslash. True when the text then holds a backslash before a letter, as `\p{L}` of a regular
/// expression or `\\u{..}` of a text that writes an escape itself does.
fn escape(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, raw: bool) -> bool {
    if raw {
        return chars.next_if(char::is_ascii_alphabetic).is_some();
    }
    match chars.next() {
        Some('u') => {
            chars.by_ref().find(|c| *c == '}');
            false
        }
        Some('\\') => chars.next_if(char::is_ascii_alphabetic).is_some(),
        _ => false,
    }
}

/// The placeholder whose `{` was just read.
fn placeholder(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<Placeholder> {
    let mut inner = String::new();
    loop {
        match chars.next()? {
            '}' => break,
            '{' => return None,
            c => inner.push(c),
        }
    }
    let (name, spec) = inner.split_once(':').map_or((inner.as_str(), ""), |(name, spec)| (name, spec));
    if !identifier(name) {
        return None;
    }
    let mut names = vec![name.to_owned()];
    names.extend(spec_names(spec)?);
    Some(Placeholder { text: format!("{{{inner}}}"), names })
}

fn identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_') && chars.all(|c| c.is_alphanumeric() || c == '_') && name != "_"
}

/// The names that a format spec `[[fill]align][sign][#][0][width][.precision][type]` takes, `None` when it is none.
fn spec_names(spec: &str) -> Option<Vec<String>> {
    let align = ['<', '^', '>'];
    let mut chars = spec.chars();
    let mut rest = match (chars.next(), chars.next()) {
        (Some(_), Some(second)) if align.contains(&second) => chars.as_str(),
        (Some(first), _) if align.contains(&first) => &spec[1..],
        _ => spec,
    };
    rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
    rest = rest.strip_prefix('#').unwrap_or(rest);
    let mut names = Vec::new();
    rest = count(rest.strip_prefix('0').unwrap_or(rest), &mut names);
    if let Some(precision) = rest.strip_prefix('.') {
        rest = count(precision, &mut names);
        if rest.len() == precision.len() {
            return None;
        }
    }
    ["", "?", "x?", "X?", "o", "x", "X", "p", "b", "e", "E"].contains(&rest).then_some(names)
}

/// Takes a width or a precision off the front of `spec`: digits, or `name$`, whose name is added to `names`.
fn count<'a>(spec: &'a str, names: &mut Vec<String>) -> &'a str {
    if let Some((name, rest)) = spec.split_once('$')
        && identifier(name)
    {
        names.push(name.to_owned());
        return rest;
    }
    spec.trim_start_matches(|c: char| c.is_ascii_digit())
}
