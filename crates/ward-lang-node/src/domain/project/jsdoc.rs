//! The JSDoc tags of the top-level declarations of a file, by declared name: `@deprecated`,
//! `@experimental`, `@developerPreview` and the visibility tags `@public`, `@package`, `@private`
//! and `@access`. A tag counts only in a block comment that opens with `/**` and sits right before
//! the declaration, as the language servers read it.
//!
//! shortcut: a comment documents a declaration only when it is the last thing before the first token
//! of the declaration, and only the first name of `export const a = 1, b = 2` is tagged; members of
//! classes, interfaces and namespaces are not read; upgrade by attaching comments to every
//! declarator and member.

use super::tokens::{IDENTIFIER, Tokens, signed};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const COMMENT: &str = "comment";
const DOC_OPEN: &str = "/**";
const MODIFIERS: [&str; 5] = ["export", "default", "declare", "async", "abstract"];
const KEYWORDS: [&str; 9] = [
    "const", "let", "var", "function", "class", "interface", "type", "enum", "namespace",
];
const VISIBILITY: [&str; 3] = ["public", "package", "private"];

/// The tags one JSDoc block gives its declaration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    pub(crate) names: BTreeSet<String>,
    pub(crate) access: Option<String>,
}

impl Tags {
    /// Whether the block holds the tag `@name`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// The visibility the block sets: `public`, `package` or `private`, from the tag of that name or
    /// from `@access`.
    #[must_use]
    pub fn visibility(&self) -> Option<&str> {
        self.access.as_deref()
    }

    fn read(comment: &str) -> Self {
        let mut tags = Self::default();
        for line in comment.lines() {
            let line = line.trim_start().trim_start_matches('/').trim_start_matches('*').trim_start();
            let Some(rest) = line.strip_prefix('@') else { continue };
            let mut words = rest.split_whitespace();
            let name = words.next().unwrap_or("").trim_end_matches("*/");
            if name == "access" {
                tags.access = words.next().filter(|word| VISIBILITY.contains(word)).map(str::to_owned);
            } else if VISIBILITY.contains(&name) {
                tags.access = Some(name.to_owned());
            }
            if !name.is_empty() {
                tags.names.insert(name.to_owned());
            }
        }
        tags
    }
}

fn collect_docs<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == COMMENT && node.fields.get("text").is_some_and(|text| text.starts_with(DOC_OPEN)) {
        found.push(node);
    }
    node.children.iter().for_each(|child| collect_docs(child, found));
}

/// The top-level declarations that a comment before them tags `@public` or `@beta`, by name. Knip
/// reads these two in any comment, not only in a JSDoc block, but not in one that trails code.
#[must_use]
pub fn public_names(tree: &SyntaxNode) -> BTreeSet<String> {
    let mut comments = Vec::new();
    collect_comments(tree, &mut comments);
    let tokens = Tokens::of(tree);
    let starts: Vec<usize> = (0..signed(tokens.len())).map(|i| tokens.span(i).start_offset()).collect();
    // the brace depth before each token, counted once for every comment
    let depths: Vec<i32> = (0..signed(tokens.len()))
        .scan(0, |depth, i| {
            let before = *depth;
            *depth += i32::from(tokens.is_punctuation(i, "{")) - i32::from(tokens.is_punctuation(i, "}"));
            Some(before)
        })
        .collect();
    comments
        .into_iter()
        .filter(|comment| {
            let tags = Tags::read(comment.fields.get("text").map_or("", String::as_str));
            tags.has("public") || tags.has("beta")
        })
        .filter_map(|comment| {
            let next = starts.partition_point(|&start| start < comment.span.end_offset());
            let trails = next.checked_sub(1).is_some_and(|last| tokens.span(signed(last)).end_line() == comment.span.start_line());
            (!trails && depths.get(next) == Some(&0)).then(|| declared_name(&tokens, signed(next))).flatten()
        })
        .collect()
}

fn collect_comments<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    if node.kind == COMMENT {
        found.push(node);
    }
    node.children.iter().for_each(|child| collect_comments(child, found));
}

/// The tags of each top-level declaration of `tree` that a JSDoc block documents, by name.
#[must_use]
pub fn declaration_tags(tree: &SyntaxNode) -> BTreeMap<String, Tags> {
    let mut docs = Vec::new();
    collect_docs(tree, &mut docs);
    let tokens = Tokens::of(tree);
    let mut found = BTreeMap::new();
    for doc in docs {
        let Some(first) = first_token_after(&tokens, doc.span.end_offset()) else { continue };
        if depth_at(&tokens, first) != 0 {
            continue;
        }
        if let Some(name) = declared_name(&tokens, first) {
            let text = doc.fields.get("text").map_or("", String::as_str);
            found.insert(name, Tags::read(text));
        }
    }
    found
}

fn first_token_after(tokens: &Tokens<'_>, offset: usize) -> Option<isize> {
    (0..signed(tokens.len())).find(|&i| tokens.span(i).start_offset() >= offset)
}

fn depth_at(tokens: &Tokens<'_>, at: isize) -> i32 {
    (0..at).fold(0, |depth, i| {
        if tokens.is_punctuation(i, "{") {
            depth + 1
        } else if tokens.is_punctuation(i, "}") {
            depth - 1
        } else {
            depth
        }
    })
}

/// The name the declaration that starts at token `at` binds.
fn declared_name(tokens: &Tokens<'_>, at: isize) -> Option<String> {
    let mut i = at;
    while MODIFIERS.contains(&tokens.text(i)) {
        i += 1;
    }
    if tokens.text(i) == "const" && tokens.text(i + 1) == "enum" {
        i += 1;
    }
    if !KEYWORDS.contains(&tokens.text(i)) {
        return None;
    }
    i += 1;
    if tokens.is_punctuation(i, "*") {
        i += 1;
    }
    (tokens.kind(i) == IDENTIFIER).then(|| tokens.text(i).to_owned())
}
