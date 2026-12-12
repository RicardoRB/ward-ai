//! The sentence `@stoplight/better-ajv-errors` makes of one ajv error.
use super::error::SchemaError;
use super::pointers::Pointers;
use crate::domain::document::{DocNode, Kind};

/// Words `error`; `property_path` names the root value when the error is about it.
pub(super) fn of(error: &SchemaError, data: &DocNode, property_path: &[String]) -> String {
    match error.keyword.as_str() {
        "additionalProperties" => {
            format!("Property \"{}\" is not expected to be here", error.detail)
        }
        "type" => type_error(error, property_path),
        "errorMessage" => error.message.clone(),
        "enum" => enumeration(error, data, property_path),
        _ => format!(
            "{} {}",
            pretty(error, data, property_path),
            clean(&error.message)
        ),
    }
}

fn type_error(error: &SchemaError, property_path: &[String]) -> String {
    match name(&error.instance_path, property_path) {
        Some(name) => format!("\"{name}\" property type {}", error.message),
        None => format!("Value type {}", error.message),
    }
}

fn enumeration(error: &SchemaError, data: &DocNode, property_path: &[String]) -> String {
    let values: Vec<String> = error.allowed.iter().map(allowed).collect();
    let text = format!(
        "{} {}: {}",
        pretty(error, data, property_path),
        error.message,
        values.join(", ")
    );
    match Pointers::at(data, &error.instance_path) {
        Some(current) if current.kind == Kind::String => {
            format!("{text}{}", suggestion(&current.text, &error.allowed))
        }
        _ => text,
    }
}

/// An allowed value as it is listed in a message.
pub(super) fn allowed(value: &DocNode) -> String {
    match value.kind {
        Kind::String => format!("\"{}\"", value.text),
        Kind::Null => "null".to_owned(),
        Kind::Array => "[]".to_owned(),
        Kind::Object => "{}".to_owned(),
        _ => value.text.clone(),
    }
}

/// The `Did you mean` sentence for the closest allowed string, or empty.
pub(super) fn suggestion(value: &str, allowed: &[DocNode]) -> String {
    let best = allowed
        .iter()
        .filter(|candidate| candidate.kind == Kind::String)
        .map(|candidate| candidate.text.as_str())
        .min_by_key(|candidate| distance(candidate, value));
    match best {
        Some(text)
            if allowed.len() == 1 || distance(text, value) < text.encode_utf16().count() =>
        {
            format!(". Did you mean \"{text}\"?")
        }
        _ => String::new(),
    }
}

/// The Levenshtein distance over UTF-16 units, which `leven` computes.
fn distance(left: &str, right: &str) -> usize {
    let left: Vec<u16> = left.encode_utf16().collect();
    let right: Vec<u16> = right.encode_utf16().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    for (i, &a) in left.iter().enumerate() {
        let mut diagonal = previous[0];
        previous[0] = i + 1;
        for (j, &b) in right.iter().enumerate() {
            let above = previous[j + 1];
            let cost = usize::from(a != b);
            previous[j + 1] = (previous[j + 1] + 1).min(previous[j] + 1).min(diagonal + cost);
            diagonal = above;
        }
    }
    previous[right.len()]
}

fn pretty(error: &SchemaError, data: &DocNode, property_path: &[String]) -> String {
    match name(&error.instance_path, property_path) {
        Some(name) => format!("\"{name}\" property"),
        None => capitalized(Pointers::at(data, &error.instance_path).as_ref()),
    }
}

fn capitalized(value: Option<&DocNode>) -> String {
    match value.map(|node| node.kind) {
        None => "Undefined",
        Some(Kind::String) => "String",
        Some(Kind::Number) => "Number",
        Some(Kind::Boolean) => "Boolean",
        Some(_) => "Object",
    }
    .to_owned()
}

/// The last segment of the instance path, or the last name of the validated value's path.
pub(super) fn name(instance_path: &str, property_path: &[String]) -> Option<String> {
    match instance_path.rfind('/') {
        Some(slash) => Some(instance_path[slash + 1..].to_owned()),
        None => property_path.last().cloned(),
    }
}

fn clean(message: &str) -> String {
    message.replace(['\'', '"'], "\"").replace("NOT", "not")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::document::parse_doc_node;

    #[test]
    fn a_value_is_named_by_its_kind_and_a_missing_one_is_undefined() {
        let document = parse_doc_node("a.json", r#"{"s": "x", "n": 1, "b": true, "o": {}}"#).expect("document");
        let named: Vec<String> = ["s", "n", "b", "o"].iter().map(|key| capitalized(document.get(key))).collect();
        assert_eq!(named, ["String", "Number", "Boolean", "Object"]);
        assert_eq!(capitalized(None), "Undefined");
    }

    #[test]
    fn a_name_is_the_last_segment_of_the_instance_path_or_of_the_property_path() {
        assert_eq!(name("/a/b", &[]).as_deref(), Some("b"));
        assert_eq!(name("", &["x".to_owned(), "y".to_owned()]).as_deref(), Some("y"));
        assert_eq!(name("", &[]), None);
    }
}
