//! What the role table says about one JSX element, as Biome 2.5.15's `AriaRoles` decides it
//! (crates/biome_aria/src/roles.rs), how a static ARIA value is read, and how a tabIndex is read.
use super::jsx;
use super::table::{AriaRoleTable, AttributeRow, ElementFacts};
use ward_analysis_api::domain::ir::SyntaxNode;

const NULL_VALUES: [&str; 2] = ["{null}", "{undefined}"];
const STATIC_BY_NAME: [&str; 13] = [
    "canvas",
    "embed",
    "iframe",
    "video",
    "audio",
    "input",
    "dl",
    "label",
    "legend",
    "ruby",
    "pre",
    "figcaption",
    "br",
];
const NOT_STATIC_BY_NAME: [&str; 11] = [
    "s", "hgroup", "meta", "base", "title", "basefont", "head", "script", "noscript", "template",
    "style",
];
const NO_CONCEPT: [&str; 15] = [
    "body", "br", "details", "dir", "frame", "iframe", "label", "mark", "marquee", "menu", "meter",
    "optgroup", "pre", "progress", "ruby",
];
const U32_DIGITS: usize = 10;

/// The attributes an element has, and the static value of each one that has one.
#[must_use]
pub fn facts(element: &SyntaxNode) -> ElementFacts {
    let mut facts = ElementFacts::default();
    for attribute in jsx::attributes(element) {
        let name = jsx::name(attribute);
        if let Some(value) = jsx::literal(attribute) {
            facts.literals.insert(name.clone(), value);
        }
        facts.present.insert(name);
    }
    facts
}

/// Whether the element named `name`, with these facts, is non-interactive, as Biome's
/// `is_not_interactive_element` decides it.
#[must_use]
pub fn is_not_interactive(table: &AriaRoleTable, name: &str, facts: &ElementFacts) -> bool {
    match name {
        "header" | "a" | "area" => false,
        "svg" => true,
        "input" => facts
            .literals
            .get("type")
            .is_some_and(|kind| kind == "hidden"),
        _ => NO_CONCEPT.contains(&name) || implicit_non_interactive(table, name, facts),
    }
}

fn implicit_non_interactive(table: &AriaRoleTable, name: &str, facts: &ElementFacts) -> bool {
    table
        .implicit_role(name, facts)
        .and_then(|role| table.role(role))
        .is_some_and(|row| row.non_interactive)
}

/// Whether the element itself is non-interactive.
#[must_use]
pub fn element_not_interactive(table: &AriaRoleTable, element: &SyntaxNode) -> bool {
    is_not_interactive(table, &jsx::element_name(element), &facts(element))
}

/// The role an element has: its first concrete role token, else its implicit role.
#[must_use]
pub fn role_of(table: &AriaRoleTable, element: &SyntaxNode, source: &str) -> Option<String> {
    let explicit = jsx::attribute_named(element, "role").and_then(|attribute| {
        let tokens = jsx::tokens(attribute, source);
        table.first_concrete(&tokens).map(str::to_owned)
    });
    explicit.or_else(|| {
        table
            .implicit_role(&jsx::element_name(element), &facts(element))
            .map(str::to_owned)
    })
}

/// Whether the element is hidden from assistive technology: a truthy aria-hidden or a hidden
/// input.
#[must_use]
pub fn hidden(element: &SyntaxNode) -> bool {
    let facts = facts(element);
    let aria_hidden = facts.present.contains("aria-hidden")
        && facts
            .literals
            .get("aria-hidden")
            .is_none_or(|literal| !(literal.is_empty() || literal == "false"));
    aria_hidden
        || jsx::element_name(element) == "input"
            && facts
                .literals
                .get("type")
                .is_some_and(|kind| kind == "hidden")
}

/// Whether the element is editable: contentEditable set to the static value true.
#[must_use]
pub fn content_editable(element: &SyntaxNode) -> bool {
    facts(element)
        .literals
        .get("contentEditable")
        .is_some_and(|value| value == "true")
}

/// Whether the element is a component (a name that is not a plain element name).
#[must_use]
pub fn component(element: &SyntaxNode) -> bool {
    !jsx::is_dom_element(element)
}

/// Whether the element name is a custom element: lower case, with a dash.
#[must_use]
pub fn custom_element(element: &SyntaxNode) -> bool {
    let name = jsx::element_name(element);
    name.contains('-') && name == name.to_lowercase()
}

/// Whether the element has an event handler of one of the groups, with a value other than null.
#[must_use]
pub fn has_event_handler(table: &AriaRoleTable, groups: &[&str], element: &SyntaxNode) -> bool {
    jsx::attributes(element)
        .into_iter()
        .filter(|attribute| table.is_handler(groups, &jsx::name(attribute)))
        .any(|attribute| !NULL_VALUES.contains(&jsx::value_text(attribute).as_str()))
}

/// Whether the element's value is null or undefined written as an expression.
#[must_use]
pub fn null_value(attribute: &SyntaxNode) -> bool {
    NULL_VALUES.contains(&jsx::value_text(attribute).as_str())
}

/// Whether the element is static, as Biome's no-static-element-interactions reads it: not a "not
/// static" element by name, and by role either absent, presentation or generic.
#[must_use]
pub fn static_element(table: &AriaRoleTable, element: &SyntaxNode, source: &str) -> bool {
    let name = jsx::element_name(element);
    let name = name.as_str();
    !STATIC_BY_NAME.contains(&name)
        && (NOT_STATIC_BY_NAME.contains(&name)
            || role_of(table, element, source)
                .is_none_or(|role| role == "presentation" || role == "generic"))
}

/// Whether `raw` is a valid value of the attribute, as Biome's `AriaValueType::contains` decides
/// it. An empty value is never valid, and a value type that is not listed accepts any value.
#[must_use]
pub fn valid_value(attribute: &AttributeRow, raw: &str) -> bool {
    !raw.is_empty() && valid_for_type(attribute, raw)
}

fn valid_for_type(attribute: &AttributeRow, raw: &str) -> bool {
    match attribute.value_type.as_str() {
        "true/false" => matches!(raw, "false" | "true"),
        "true/false/undefined" => matches!(raw, "undefined" | "false" | "true"),
        "tristate" => matches!(raw, "false" | "true" | "mixed"),
        "integer" => within_u32(raw),
        "number" => is_number(raw),
        "ID reference" => !raw.contains(jsx::is_java_space),
        "ID reference list" => true,
        "token" => attribute.values.contains(raw),
        "token list" => jsx::split_spaces(raw).all(|token| attribute.values.contains(token)),
        _ => true,
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn within_u32(raw: &str) -> bool {
    let unsigned = raw.strip_prefix('+').unwrap_or(raw);
    digits(unsigned) && unsigned.len() <= U32_DIGITS && unsigned.parse::<u32>().is_ok()
}

/// `[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?`, written out.
fn is_number(raw: &str) -> bool {
    let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], Some(&unsigned[at + 1..])),
        None => (unsigned, None),
    };
    let exponent_ok =
        exponent.is_none_or(|text| digits(text.strip_prefix(['+', '-']).unwrap_or(text)));
    let mantissa_ok = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            (digits(whole) || whole.is_empty() && digits(fraction))
                && (fraction.is_empty() || digits(fraction))
        }
        None => digits(mantissa),
    };
    exponent_ok && mantissa_ok
}

/// How the focusable rules read a tabIndex, as Biome 2.5.15's no-aria-hidden-on-focusable reads
/// it. A non-negative integer makes the element focusable; a negative integer, a non-numeric
/// expression or a missing value blocks the report; a value that does not parse (a decimal, a
/// template, a string with spaces) leaves the decision to the element's own interactivity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabIndexReading {
    /// The tabIndex is zero or more: the element is focusable.
    NonNegative,
    /// The tabIndex blocks the report whatever the element is.
    Blocked,
    /// The tabIndex does not read as a number: the element's interactivity decides.
    Unreadable,
}

impl TabIndexReading {
    /// The reading of one tabIndex attribute, given the source its value is read from.
    #[must_use]
    pub fn of(attribute: &SyntaxNode, source: &str) -> Self {
        let Some(value) = jsx::value(attribute) else {
            return Self::Blocked;
        };
        let raw = jsx::raw(value, source);
        if let Some(inner) = jsx::braced(raw) {
            return Self::expression(inner);
        }
        if jsx::is_quoted(raw) {
            Self::string(jsx::unquoted(raw))
        } else {
            Self::Unreadable
        }
    }

    fn string(text: &str) -> Self {
        if digits(text.strip_prefix(['+', '-']).unwrap_or(text)) {
            Self::integer(text)
        } else {
            Self::Unreadable
        }
    }

    fn expression(inner: &str) -> Self {
        if digits(inner) {
            return Self::integer(inner);
        }
        let decimal = inner
            .split_once('.')
            .is_some_and(|(whole, fraction)| digits(whole) && digits(fraction));
        if decimal {
            Self::Unreadable
        } else {
            Self::Blocked
        }
    }

    /// An integer that fits an i32 reads by its sign; one that does not fit is unreadable.
    fn integer(text: &str) -> Self {
        match text.parse::<i32>() {
            Ok(value) if value >= 0 => Self::NonNegative,
            Ok(_) => Self::Blocked,
            Err(_) => Self::Unreadable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn row(value_type: &str, values: &[&str]) -> AttributeRow {
        AttributeRow {
            name: "aria-x".to_owned(),
            value_type: value_type.to_owned(),
            values: values
                .iter()
                .map(|value| (*value).to_owned())
                .collect::<BTreeSet<_>>(),
        }
    }

    #[test]
    fn values_are_read_by_their_type() {
        assert!(valid_value(&row("number", &[]), "-1.5e3"));
        assert!(valid_value(&row("number", &[]), ".5"));
        assert!(valid_value(&row("number", &[]), "5."));
        assert!(!valid_value(&row("number", &[]), "."));
        assert!(!valid_value(&row("number", &[]), "1e"));
        assert!(valid_value(&row("integer", &[]), "+4294967295"));
        assert!(!valid_value(&row("integer", &[]), "4294967296"));
        assert!(!valid_value(&row("ID reference", &[]), "a b"));
        assert!(valid_value(&row("token list", &["a", "b"]), " a b "));
        assert!(!valid_value(&row("token", &["a"]), "b"));
        assert!(!valid_value(&row("anything", &[]), ""));
    }
}
