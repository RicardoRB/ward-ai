//! Finds the resources a file defines: a file under `res/<type>/` is one resource named after the
//! file, and a `values` file defines one resource per child of its `resources` root.
use super::nodes::{attribute, name, value};
use crate::domain::syntax;
use regex::Regex;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

static RES_FILE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?:^|/)res/([a-z]+)(?:-[^/]+)?/([^/]+)\.xml$").ok());

const FILE_TYPES: [&str; 6] = ["layout", "menu", "xml", "drawable", "color", "navigation"];

/// An Android resource by its type and its name, written the way the generated `R` class writes
/// it: a dot of an XML name is an underscore, so `Theme.App` and `Theme_App` are one resource.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourceKey {
    pub kind: String,
    pub name: String,
}

impl ResourceKey {
    pub fn of(kind: &str, name: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            name: name.replace('.', "_"),
        }
    }
}

/// A resource and the node that defines it.
pub struct Definition<'a> {
    pub key: ResourceKey,
    pub node: &'a SyntaxNode,
}

fn value_type(element: &str) -> Option<&'static str> {
    match element {
        "string" => Some("string"),
        "color" => Some("color"),
        "dimen" => Some("dimen"),
        "bool" => Some("bool"),
        "integer" => Some("integer"),
        "style" => Some("style"),
        "plurals" => Some("plurals"),
        "string-array" | "integer-array" | "array" => Some("array"),
        "drawable" => Some("drawable"),
        _ => None,
    }
}

/// The resources the file at `path` defines; none when it is not a resource file.
pub fn definitions<'a>(path: &str, root: &'a SyntaxNode) -> Vec<Definition<'a>> {
    let Some(file) = RES_FILE.as_ref().and_then(|pattern| pattern.captures(path)) else {
        return Vec::new();
    };
    if root.kind != syntax::ELEMENT {
        return Vec::new();
    }
    let directory = &file[1];
    if directory == "values" {
        return values(root);
    }
    if FILE_TYPES.contains(&directory) {
        return vec![Definition {
            key: ResourceKey::of(directory, &file[2]),
            node: root,
        }];
    }
    Vec::new()
}

fn values(root: &SyntaxNode) -> Vec<Definition<'_>> {
    root.children
        .iter()
        .filter(|child| child.kind == syntax::ELEMENT)
        .filter_map(|child| {
            let kind = value_type(name(child))?;
            let named = attribute(child, "", "name")?;
            Some(Definition {
                key: ResourceKey::of(kind, value(named)),
                node: child,
            })
        })
        .collect()
}
