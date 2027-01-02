//! The `annotation-use-style` check: how the elements of an annotation are written.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const ALWAYS: &str = "always";
const NEVER: &str = "never";
const IGNORE: &str = "ignore";
const EXPANDED: &str = "expanded";
const COMPACT: &str = "compact";
const COMPACT_NO_ARRAY: &str = "compact-no-array";
const EMPTY: &str = "()";

/// The three options of the rule.
#[derive(Debug, Clone)]
pub struct StyleOptions {
    /// `always`, `never` or `ignore`.
    pub closing_parens: String,
    /// `compact`, `compact-no-array`, `expanded` or `ignore`.
    pub element_style: String,
    /// `always`, `never` or `ignore`.
    pub trailing_array_comma: String,
}

impl StyleOptions {
    /// The options, or the name of the one whose value is not allowed.
    ///
    /// # Errors
    /// Names the option and its value when the value is not one the check accepts.
    pub fn validated(self) -> Result<Self, String> {
        let closing = [ALWAYS, NEVER, IGNORE];
        let element = [COMPACT, COMPACT_NO_ARRAY, EXPANDED, IGNORE];
        for (name, value, allowed) in [
            ("closing-parens", &self.closing_parens, &closing[..]),
            ("element-style", &self.element_style, &element[..]),
            (
                "trailing-array-comma",
                &self.trailing_array_comma,
                &closing[..],
            ),
        ] {
            if !allowed.contains(&value.as_str()) {
                return Err(format!("{name} cannot be {value}"));
            }
        }
        Ok(self)
    }
}

/// An annotation written against the options.
pub fn annotation_use_style(options: StyleOptions) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == "annotation")
            .into_iter()
            .filter(|visit| is_bad(&options, visit.node))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn is_bad(options: &StyleOptions, annotation: &SyntaxNode) -> bool {
    let inner = annotation
        .children
        .iter()
        .find(|child| child.kind == "annotationFieldValues")
        .map(text);
    let inner = inner.as_deref();
    bad_parens(options, inner) || bad_elements(options, inner) || bad_trailing_comma(options, inner)
}

fn bad_parens(options: &StyleOptions, inner: Option<&str>) -> bool {
    match options.closing_parens.as_str() {
        ALWAYS => inner.is_none(),
        NEVER => inner == Some(EMPTY),
        _ => false,
    }
}

fn bad_elements(options: &StyleOptions, inner: Option<&str>) -> bool {
    let style = options.element_style.as_str();
    let Some(inner) = inner else {
        return false;
    };
    if style == IGNORE || inner == EMPTY {
        return false;
    }
    let elements = elements(&inner[1..inner.len() - 1]);
    if style == EXPANDED {
        return elements
            .iter()
            .any(|element| named_prefix(element).is_none());
    }
    elements.len() == 1 && bad_single(style, &elements[0])
}

fn bad_single(style: &str, element: &str) -> bool {
    let named = named_value(element);
    if style == COMPACT {
        return named.is_some();
    }
    style == COMPACT_NO_ARRAY && is_single_array(named.unwrap_or(element))
}

fn is_single_array(element: &str) -> bool {
    let value = element.trim();
    value.starts_with('{')
        && value.ends_with('}')
        && elements(&value[1..value.len() - 1]).len() == 1
}

fn bad_trailing_comma(options: &StyleOptions, inner: Option<&str>) -> bool {
    let style = options.trailing_array_comma.as_str();
    let Some(inner) = inner else {
        return false;
    };
    if style == IGNORE || !inner.contains('{') {
        return false;
    }
    let trailing = has_trailing_comma(inner);
    if style == ALWAYS { !trailing } else { trailing }
}

/// Whether a comma is followed by optional white space and a closing brace.
fn has_trailing_comma(inner: &str) -> bool {
    inner
        .match_indices(',')
        .any(|(at, _)| inner[at + 1..].trim_start().starts_with('}'))
}

/// The text after `name =` when the element starts with an identifier and an equals sign.
fn named_prefix(element: &str) -> Option<&str> {
    let rest = element.trim_start();
    let end = rest
        .char_indices()
        .find(|(index, c)| !is_identifier_char(*c, *index))
        .map_or(rest.len(), |(index, _)| index);
    if end == 0 {
        return None;
    }
    rest[end..].trim_start().strip_prefix('=')
}

fn is_identifier_char(c: char, index: usize) -> bool {
    c == '_' || c.is_ascii_alphabetic() || (index > 0 && c.is_ascii_digit())
}

/// The text after `value =`.
fn named_value(element: &str) -> Option<&str> {
    let rest = element.trim_start().strip_prefix("value")?;
    Some(rest.trim_start().strip_prefix('=')?.trim_start())
}

fn bracket_step(c: char) -> i32 {
    match c {
        '(' | '{' => 1,
        ')' | '}' => -1,
        _ => 0,
    }
}

/// Splits the arguments of an annotation at the commas outside brackets and strings.
fn elements(arguments: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0;
    let mut quoted = false;
    for c in arguments.chars() {
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            depth += bracket_step(c);
        }
        if c == ',' && depth == 0 && !quoted {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}
