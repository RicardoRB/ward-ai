//! Checks on the block tags and inline tags of Javadoc: where a tag may stand, which tags exist,
//! and the forms of a tag that Javadoc cannot read.
use crate::domain::checks::javadoc::comment_tags::COMMENT_OPENING;
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::javadoc::comment_tags::{
    MODIFIER_KINDS, Row, Tag, comment_text, documented_by, first_word, is_javadoc, kinds_of,
    methods, parameter_names, rows_of, tags_of,
};
use crate::domain::checks::javadoc::javadoc_regions::{Kind, blanked};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn javadocs(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(root)
        .into_iter()
        .filter(|n| is_javadoc(n))
        .collect()
}

// ---- tags on the wrong declaration ----

const FIELDS: [&str; 1] = ["fieldDeclaration"];
const TYPES: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];
const PACKAGES: [&str; 1] = ["packageDeclaration"];

const NOT_ON_FIELD: [&str; 6] = [
    "@param",
    "@return",
    "@throws",
    "@exception",
    "@author",
    "@version",
];
const NOT_ON_TYPE: [&str; 3] = ["@return", "@throws", "@exception"];
const NOT_ON_PACKAGE: [&str; 4] = ["@param", "@return", "@throws", "@exception"];

fn misplaced(kinds: &'static [&'static str], banned: &'static [&'static str]) -> FindBoxed {
    Box::new(move |root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| kinds.contains(&k)) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else {
                continue;
            };
            hits.extend(
                tags_of(comment)
                    .into_iter()
                    .filter(|tag| banned.contains(&tag.name.as_str()))
                    .map(|tag| Hit::with(tag.span, tag.name)),
            );
        }
        hits
    })
}

/// A block tag that only a method or a constructor takes, in the Javadoc of a field.
pub fn tags_on_field() -> FindBoxed {
    misplaced(&FIELDS, &NOT_ON_FIELD)
}

/// A block tag that only a method or a constructor takes, in the Javadoc of a type.
pub fn tags_on_type() -> FindBoxed {
    misplaced(&TYPES, &NOT_ON_TYPE)
}

/// A block tag that only a method or a constructor takes, in the Javadoc of a package.
pub fn tags_on_package() -> FindBoxed {
    misplaced(&PACKAGES, &NOT_ON_PACKAGE)
}

// ---- @param order ----

/// A `@param` tag that comes after the tag of a parameter declared later.
pub fn param_order() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &methods_only) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else {
                continue;
            };
            let declared = parameter_names(visit.node);
            let mut previous: Option<usize> = None;
            for tag in tags_of(comment).iter().filter(|t| t.name == "@param") {
                let named = first_word(&tag.description);
                let Some(index) = declared.iter().position(|p| p == named) else {
                    continue;
                };
                if previous.is_some_and(|p| index < p) {
                    hits.push(Hit::with(tag.span, named));
                }
                previous = Some(index);
            }
        }
        hits
    })
}

fn methods_only(kind: &str) -> bool {
    methods(kind)
}

// ---- tags that Javadoc does not know ----

const BLOCK_TAGS: [&str; 19] = [
    "@apiNote",
    "@author",
    "@deprecated",
    "@exception",
    "@hidden",
    "@implNote",
    "@implSpec",
    "@param",
    "@provides",
    "@return",
    "@see",
    "@serial",
    "@serialData",
    "@serialField",
    "@since",
    "@spec",
    "@throws",
    "@uses",
    "@version",
];

/// A block tag that Javadoc does not define.
pub fn unrecognised_tag() -> FindBoxed {
    Box::new(|root, _| {
        javadocs(root)
            .into_iter()
            .flat_map(tags_of)
            .filter(|tag| !BLOCK_TAGS.contains(&tag.name.as_str()))
            .map(|tag| Hit::with(tag.span, tag.name))
            .collect()
    })
}

/// An `@exception` tag, which `@throws` replaces.
pub fn exception_tag() -> FindBoxed {
    tag_where(|tag| tag.name == "@exception")
}

/// A `@see` tag that holds a URL, which Javadoc rejects: a link belongs in an HTML anchor.
pub fn url_in_see() -> FindBoxed {
    tag_where(|tag| {
        tag.name == "@see"
            && (tag.description.starts_with("http://") || tag.description.starts_with("https://"))
    })
}

fn tag_where(wanted: fn(&Tag) -> bool) -> FindBoxed {
    Box::new(move |root, _| {
        javadocs(root)
            .into_iter()
            .flat_map(tags_of)
            .filter(&wanted)
            .map(|tag| Hit::at(tag.span))
            .collect()
    })
}

// ---- a block tag in the middle of a line ----

const LINE_TAGS: [&str; 12] = [
    "author",
    "deprecated",
    "exception",
    "param",
    "return",
    "see",
    "serial",
    "serialData",
    "serialField",
    "since",
    "throws",
    "version",
];

/// Where the text of a row starts: after the opening `/**`, the leading asterisk and the spaces.
fn content_start(row: &Row, chars: &[char]) -> usize {
    let mut at = if row.index == 0 && row.text.starts_with(COMMENT_OPENING) {
        COMMENT_OPENING.len()
    } else {
        0
    };
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    while row.index > 0 && at < chars.len() && chars[at] == '*' {
        at += 1;
    }
    while at < chars.len() && chars[at].is_whitespace() {
        at += 1;
    }
    at
}

fn tag_name(chars: &[char], from: usize) -> String {
    chars[from..]
        .iter()
        .take_while(|c| c.is_alphanumeric())
        .collect()
}

/// A block tag in a row that does not start with it: Javadoc reads it as plain text.
pub fn block_tag_location() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            let mut depth = 0_i32;
            let mut preformatted = false;
            let written: Vec<char> = comment_text(comment).chars().collect();
            let shown: String = blanked(&written, &[Kind::Hidden]).into_iter().collect();
            for (row, seen) in rows_of(comment).into_iter().zip(shown.split('\n')) {
                let chars: Vec<char> = seen.chars().collect();
                let start = content_start(&row, &chars);
                preformatted = preformatted || row.text.contains("<pre");
                for (at, c) in chars.iter().enumerate().skip(start) {
                    match c {
                        '{' => depth += 1,
                        '}' => depth = (depth - 1).max(0),
                        '@' if at > start
                            && depth == 0
                            && !preformatted
                            && chars[at - 1].is_whitespace()
                            && LINE_TAGS.contains(&tag_name(&chars, at + 1).as_str()) =>
                        {
                            hits.push(Hit::with(
                                row.at(at, comment.span),
                                tag_name(&chars, at + 1),
                            ));
                        }
                        _ => {}
                    }
                }
                preformatted = preformatted && !row.text.contains("</pre>");
            }
        }
        hits
    })
}

// ---- inline tags ----

const INLINE_TAGS: &str = "code|link|linkplain|literal|value|inheritDoc|docRoot|index|summary|snippet|return|systemProperty";

/// An inline tag written `@{tag` or `{ @tag`, which Javadoc does not read as a tag.
pub fn malformed_inline_tag() -> FindBoxed {
    let swapped = regex(&format!("@\\{{({INLINE_TAGS})\\b"));
    let spaced = regex(&format!("\\{{\\s+@({INLINE_TAGS})\\b"));
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            for row in rows_of(comment) {
                for found in swapped
                    .captures_all(&row.text)
                    .into_iter()
                    .chain(spaced.captures_all(&row.text))
                {
                    if let Some((start, _)) = found.range(0) {
                        hits.push(Hit::with(row.at(start, comment.span), found.text(1)));
                    }
                }
            }
        }
        hits
    })
}

/// An HTML entity inside `{@code}` or `{@literal}`, where it shows up as written.
pub fn escaped_entity() -> FindBoxed {
    let entity = regex("\\{@(?:code|literal)\\s[^}]*?(&(?:lt|gt|amp);)");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            for row in rows_of(comment) {
                for found in entity.captures_all(&row.text) {
                    if let Some((start, _)) = found.range(1) {
                        hits.push(Hit::with(row.at(start, comment.span), found.text(1)));
                    }
                }
            }
        }
        hits
    })
}
