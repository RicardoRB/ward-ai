//! `str.format` calls whose lookups cannot succeed on the literal arguments.
use super::helpers::split_list;
use super::support::{Hit, Pattern, java_pattern};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

static CALL: Pattern = Pattern::new(|| {
    java_pattern("(?s)^(\"(?:[^\"\\\\]|\\\\.)*\"|'(?:[^'\\\\]|\\\\.)*')\\.format\\((.*)\\)$")
});
static KEYWORD: Pattern = Pattern::new(|| java_pattern("(?s)^([A-Za-z_]\\w*)=(?!=)(.*)$"));

fn unquote(value: &str) -> &str {
    let quoted = value.len() >= 2
        && (value.starts_with('"') || value.starts_with('\''))
        && value.ends_with(value.chars().next().unwrap_or(' '));
    if quoted {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn is_quoted(value: &str) -> bool {
    value.len() >= 2 && (value.starts_with('"') || value.starts_with('\''))
}

fn bracketed(value: &str, open: char, close: char) -> bool {
    value.len() >= 2 && value.starts_with(open) && value.ends_with(close)
}

fn sequence(value: &str) -> Option<Vec<String>> {
    let list = bracketed(value, '[', ']');
    let tuple = bracketed(value, '(', ')') && value.contains(',');
    (list || tuple).then(|| split_list(&value[1..value.len() - 1]))
}

fn dict_keys(value: &str) -> Option<BTreeSet<String>> {
    if !bracketed(value, '{', '}') {
        return None;
    }
    let mut keys = BTreeSet::new();
    for entry in split_list(&value[1..value.len() - 1]) {
        let key = entry.find(':').map_or("", |colon| entry[..colon].trim());
        if !is_quoted(key) {
            return None;
        }
        keys.insert(unquote(key).to_owned());
    }
    Some(keys)
}

struct Arguments {
    positional: Vec<String>,
    keyword: BTreeMap<String, String>,
}

fn arguments_of(items: &[String]) -> Option<Arguments> {
    let mut found = Arguments {
        positional: Vec::new(),
        keyword: BTreeMap::new(),
    };
    for item in items {
        if item.starts_with('*') {
            return None;
        }
        if let Some(named) = KEYWORD.captures(item) {
            found
                .keyword
                .insert(named.text(1).to_owned(), named.text(2).to_owned());
        } else {
            found.positional.push(item.clone());
        }
    }
    Some(found)
}

fn all_digits(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit())
}

fn accessor_fails(value: &str, accessor: &str) -> bool {
    if !accessor.is_empty() && all_digits(accessor) {
        return sequence(value)
            .zip(accessor.parse::<usize>().ok())
            .is_some_and(|(items, index)| index >= items.len());
    }
    dict_keys(value).is_some_and(|keys| !keys.contains(unquote(accessor)))
}

fn lookup_fails(base: &str, accessor: &str, args: &Arguments) -> bool {
    let value = if all_digits(base) {
        base.parse::<usize>()
            .ok()
            .and_then(|index| args.positional.get(index))
    } else {
        args.keyword.get(base)
    };
    value.is_some_and(|literal| accessor_fails(literal, accessor))
}

fn field_fails(field: &str, next: &mut usize, args: &Arguments) -> bool {
    let name = field.find([':', '!']).map_or(field, |end| &field[..end]);
    let open = name.find('[');
    let base = open.map_or(name, |at| &name[..at]);
    let resolved = if base.is_empty() {
        *next += 1;
        (*next - 1).to_string()
    } else {
        base.to_owned()
    };
    open.and_then(|at| name[at..].find(']').map(|close| (at, at + close)))
        .is_some_and(|(at, close)| lookup_fails(&resolved, &name[at + 1..close], args))
}

fn fields_fail(body: &str, args: &Arguments) -> bool {
    let chars: Vec<char> = body.chars().collect();
    let (mut next, mut index) = (0, 0);
    while index < chars.len() {
        if chars[index] == '{' && chars.get(index + 1) == Some(&'{') {
            index += 2;
        } else if chars[index] == '{' {
            let Some(end) = chars[index..].iter().position(|c| *c == '}') else {
                return false;
            };
            let field: String = chars[index + 1..index + end].iter().collect();
            if field_fails(&field, &mut next, args) {
                return true;
            }
            index += end + 1;
        } else {
            index += 1;
        }
    }
    false
}

fn invalid_lookup(source: &str) -> bool {
    let Some(call) = CALL.captures(source) else {
        return false;
    };
    arguments_of(&split_list(call.text(2)))
        .is_some_and(|args| fields_fail(unquote(call.text(1)), &args))
}

/// A `"...".format(...)` call that indexes a literal argument out of range or by a missing key.
#[must_use]
pub fn format_index(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    visits(root, &|k| k == "atom_expr")
        .into_iter()
        .filter(|v| invalid_lookup(&text(v.node)))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
