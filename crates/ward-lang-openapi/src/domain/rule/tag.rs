//! The rules about tags: the global list and the tags of the operations.
use super::{OpenApiFinding, fields, findings, javascript};
use crate::domain::document::{DocNode, Kind, OpenApiDocument, View};
use std::cmp::Ordering;
use std::collections::HashSet;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("openapi-tags", openapi_tags),
    ("openapi-tags-alphabetical", alphabetical),
    ("openapi-tags-uniqueness", uniqueness),
    ("operation-singular-tag", singular_tag),
    ("operation-tag-defined", tag_defined),
    ("operation-tags", operation_tags),
    ("tag-description", description),
];

/// The classes of characters, in the order they sort: blanks, other characters, digits, letters.
const CLASS_BLANK: u8 = 0;
const CLASS_OTHER: u8 = 1;
const CLASS_DIGIT: u8 = 2;
const CLASS_LETTER: u8 = 3;

const TAGS: &str = "tags";
const NAME: &str = "name";

/// `openapi-tags`: the top-level `tags` is a non-empty array.
pub(super) fn openapi_tags(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    non_empty_array(document, document.root(), "OpenAPI object must have non-empty \"tags\" array.")
}

/// `operation-tags`: every operation has a non-empty `tags` array.
pub(super) fn operation_tags(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .operations()
        .iter()
        .flat_map(|operation| {
            non_empty_array(document, operation.node, "Operation must have non-empty \"tags\" array.")
        })
        .collect()
}

/// Spectral's schema `{type: array, minItems: 1}` on the `tags` of `owner`.
fn non_empty_array(document: &OpenApiDocument, owner: &DocNode, message: &str) -> Vec<OpenApiFinding> {
    match document.get(owner, TAGS, View::Resolved) {
        None => vec![findings::at(document.resolve(owner), message)],
        Some(tags) if tags.kind != Kind::Array || tags.items.is_empty() => {
            vec![findings::at(tags, message)]
        }
        Some(_) => Vec::new(),
    }
}

/// `openapi-tags-alphabetical`: the global tags are sorted by name.
pub(super) fn alphabetical(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let Some(tags) = document
        .get(document.root(), TAGS, View::Resolved)
        .filter(|tags| tags.kind == Kind::Array && tags.items.len() >= 2)
    else {
        return Vec::new();
    };
    let unsorted = vec![findings::at(tags, "OpenAPI object must have alphabetical \"tags\".")];
    let mut names = Vec::new();
    for item in &tags.items {
        let tag = document.resolve(item);
        if tag.kind != Kind::Object {
            return unsorted;
        }
        names.push(tag.get(NAME).map_or("", |name| name.text.as_str()));
    }
    if names.windows(2).any(|pair| collate(pair[0], pair[1]) == Ordering::Greater) {
        unsorted
    } else {
        Vec::new()
    }
}

/// A comparison like `Collator.getInstance(Locale.ENGLISH)`.
///
/// Letters ignore case and accents first,
/// spaces and punctuation sort before digits and digits before letters, then the accents decide,
/// and a lower case letter sorts before the same upper case one.
///
/// shortcut: accents are folded for the Latin letters of Latin-1 and Latin Extended-A, and
/// punctuation sorts by code point; upgrade when a tag name needs the full locale rules.
fn collate(left: &str, right: &str) -> Ordering {
    let primary = |text: &str| -> Vec<(u8, char)> {
        text.chars().map(|c| (class(c), base(c).to_lowercase().next().unwrap_or(c))).collect()
    };
    let secondary = |text: &str| -> Vec<bool> { text.chars().map(|c| base(c) != c).collect() };
    let accents = |text: &str| -> Vec<char> {
        text.chars().map(|c| if base(c) == c { '\0' } else { c.to_lowercase().next().unwrap_or(c) }).collect()
    };
    primary(left)
        .cmp(&primary(right))
        .then_with(|| secondary(left).cmp(&secondary(right)))
        .then_with(|| accents(left).cmp(&accents(right)))
        .then_with(|| right.cmp(left))
}

/// The letter an accented Latin letter is made of, or the character itself.
fn base(character: char) -> char {
    const FOLDS: [(&str, char); 14] = [
        ("àáâãäåāăą", 'a'),
        ("ÀÁÂÃÄÅĀĂĄ", 'A'),
        ("çćĉċč", 'c'),
        ("ÇĆĈĊČ", 'C'),
        ("èéêëēĕėęě", 'e'),
        ("ÈÉÊËĒĔĖĘĚ", 'E'),
        ("ìíîïĩīĭį", 'i'),
        ("ÌÍÎÏĨĪĬĮ", 'I'),
        ("ñńņň", 'n'),
        ("ÑŃŅŇ", 'N'),
        ("òóôõöøōŏő", 'o'),
        ("ÒÓÔÕÖØŌŎŐ", 'O'),
        ("ùúûüũūŭůűų", 'u'),
        ("ÙÚÛÜŨŪŬŮŰŲ", 'U'),
    ];
    FOLDS.iter().find(|(accented, _)| accented.contains(character)).map_or(character, |(_, plain)| *plain)
}

fn class(character: char) -> u8 {
    if character.is_whitespace() {
        CLASS_BLANK
    } else if character.is_alphabetic() {
        CLASS_LETTER
    } else if character.is_numeric() {
        CLASS_DIGIT
    } else {
        CLASS_OTHER
    }
}

/// `openapi-tags-uniqueness`: no two global tags have the same name.
pub(super) fn uniqueness(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let Some(tags) = document
        .get(document.root(), TAGS, View::Resolved)
        .filter(|tags| tags.kind == Kind::Array)
    else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for item in &tags.items {
        match document.get(item, NAME, View::Resolved) {
            Some(name) if name.kind == Kind::String => names.push(name),
            _ => return Vec::new(),
        }
    }
    let mut seen = HashSet::new();
    names
        .into_iter()
        .filter(|name| !seen.insert(name.text.as_str()))
        .map(|name| {
            findings::at(name, format!("\"tags\" object contains duplicate tag name \"{}\".", name.text))
        })
        .collect()
}

/// `tag-description`: every global tag has a description.
pub(super) fn description(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .tags()
        .iter()
        .flat_map(|tag| {
            fields::require_truthy(document, tag, "Tag object must have \"description\".", &["description"])
        })
        .collect()
}

/// `operation-singular-tag`: no operation has more than one tag.
pub(super) fn singular_tag(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    document
        .parts()
        .operations()
        .iter()
        .filter_map(|operation| document.get(operation.node, TAGS, View::Resolved))
        .filter(|tags| length(tags) > 1.0)
        .map(|tags| findings::at(tags, "Operation must not have more than a single tag."))
        .collect()
}

/// The `length` of Spectral: of a string, an array or an object, or a number itself.
fn length(value: &DocNode) -> f64 {
    match value.kind {
        Kind::String => value.text.chars().map(char::len_utf16).sum::<usize>() as f64,
        Kind::Array => value.items.len() as f64,
        Kind::Object => value.entries.len() as f64,
        Kind::Number => javascript::number(&value.text),
        Kind::Boolean | Kind::Null => 0.0,
    }
}

/// `operation-tag-defined`: every operation tag is one of the global tags.
pub(super) fn tag_defined(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let defined: HashSet<&str> = document
        .parts()
        .tags()
        .iter()
        .filter_map(|item| document.get(item, NAME, View::Resolved))
        .filter(|name| name.kind == Kind::String)
        .map(|name| name.text.as_str())
        .collect();
    document
        .parts()
        .operations()
        .iter()
        .flat_map(|operation| tags_of(document, operation.node))
        .filter(|tag| tag.kind != Kind::String || !defined.contains(tag.text.as_str()))
        .map(|tag| findings::at(tag, "Operation tags must be defined in global tags."))
        .collect()
}

fn tags_of<'a>(document: &'a OpenApiDocument, operation: &'a DocNode) -> &'a [DocNode] {
    document
        .get(operation, TAGS, View::Resolved)
        .filter(|tags| tags.kind == Kind::Array)
        .map_or(&[], |tags| tags.items.as_slice())
}

#[cfg(test)]
mod tests {
    use super::collate;
    use std::cmp::Ordering;

    #[test]
    fn accents_sort_with_their_letter_and_after_the_plain_one() {
        assert_eq!(collate("é", "f"), Ordering::Less);
        assert_eq!(collate("e", "é"), Ordering::Less);
        assert_eq!(collate("éa", "eb"), Ordering::Less);
        assert_eq!(collate("a", "B"), Ordering::Less);
        assert_eq!(collate("a", "A"), Ordering::Less);
    }
}
