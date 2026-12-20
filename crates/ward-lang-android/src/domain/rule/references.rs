//! Collects the resources a file refers to: `@type/name` in the attribute values and the text of
//! an XML file, the parent of a style, and `R.type.name` in Java and Kotlin sources. A layout also
//! counts as used when a source names its view binding class, `ActivityMainBinding` for
//! `activity_main`.
use super::nodes::{attribute, name, value};
use super::resources::ResourceKey;
use crate::domain::syntax;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

static XML_REFERENCE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"@\+?(?:([A-Za-z0-9_.]+):)?([A-Za-z0-9_]+)/([A-Za-z0-9_.]+)").ok());

const BINDING: &str = "Binding";
const ANDROID: &str = "android";
const DOT: &str = ".";
/// `R`, `.`, type, `.`, name.
const R_ACCESS_TOKENS: usize = 5;
/// Offsets from the `R` token of `R.kind.name`: the dot after `R`, the kind, the dot after it and the name.
const R_KIND_DOT: usize = 1;
const R_KIND: usize = 2;
const R_NAME_DOT: usize = 3;
const R_NAME: usize = 4;

#[derive(Default)]
pub struct ResourceReferences {
    used: BTreeSet<(String, String)>,
    bindings: BTreeSet<String>,
}

impl ResourceReferences {
    fn use_key(&mut self, key: &ResourceKey) {
        self.used.insert((key.kind.clone(), key.name.clone()));
    }

    /// Adds the references of an XML file.
    pub fn add_xml(&mut self, root: &SyntaxNode) {
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            pending.extend(node.children.iter());
            let text = node.fields.get(syntax::VALUE).map_or("", String::as_str);
            for found in XML_REFERENCE.iter().flat_map(|pattern| pattern.captures_iter(text)) {
                if found.get(1).map(|package| package.as_str()) != Some(ANDROID) {
                    self.use_key(&ResourceKey::of(&found[2], &found[3]));
                }
            }
            if node.kind == syntax::ELEMENT && name(node) == "style" {
                self.add_style_parents(node);
            }
        }
    }

    /// A style refers to its `parent`, and a dotted name implies the parent before the dot.
    fn add_style_parents(&mut self, style: &SyntaxNode) {
        if let Some(parent) = attribute(style, "", "parent").map(value).filter(|parent| !parent.is_empty() && !parent.starts_with('@')) {
            self.use_key(&ResourceKey::of("style", parent));
        }
        if let Some((before, _)) = attribute(style, "", "name").map(value).and_then(|style_name| style_name.rsplit_once('.')) {
            self.use_key(&ResourceKey::of("style", before));
        }
    }

    /// Adds the references of a Java or Kotlin file, read from its tokens in order.
    pub fn add_code(&mut self, root: &SyntaxNode) {
        let mut tokens: Vec<&str> = Vec::new();
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            if node.children.is_empty() {
                tokens.push(node.fields.get("text").map_or("", String::as_str));
            } else {
                pending.extend(node.children.iter().rev());
            }
        }
        for index in 0..tokens.len() {
            self.add_access(&tokens, index);
        }
    }

    fn add_access(&mut self, tokens: &[&str], index: usize) {
        let token = tokens[index];
        if token.chars().count() > BINDING.len() && token.ends_with(BINDING) {
            self.bindings.insert(token.to_owned());
        }
        let access = token == "R" && index + R_ACCESS_TOKENS <= tokens.len() && tokens[index + R_KIND_DOT] == DOT && tokens[index + R_NAME_DOT] == DOT;
        let framework = index >= 2 && tokens[index - 1] == DOT && tokens[index - 2] == ANDROID;
        if access && !framework {
            self.use_key(&ResourceKey::of(tokens[index + R_KIND], tokens[index + R_NAME]));
        }
    }

    /// Whether something refers to the resource.
    pub fn uses(&self, key: &ResourceKey) -> bool {
        self.used.contains(&(key.kind.clone(), key.name.clone())) || key.kind == "layout" && self.bindings.contains(&binding(key))
    }
}

/// The view binding class of a layout: `activity_main` gives `ActivityMainBinding`.
fn binding(layout: &ResourceKey) -> String {
    let mut text = String::new();
    for part in layout.name.split('_').filter(|part| !part.is_empty()) {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            text.extend(first.to_uppercase());
            text.push_str(chars.as_str());
        }
    }
    text + BINDING
}
