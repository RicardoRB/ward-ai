//! What the source of a Rust file states about the types it defines: the fields of its structs,
//! the declared return types of its functions and the associated types its impls define. Only
//! what the file states is used: a name declared twice with different types, or a trait's
//! associated type that no impl of the file fixes, is unknown.
//! shortcut: a function of another file is unknown; upgrade with project-wide type facts.
use super::ascii;
use super::names::{UNKNOWN, classify, declared, declared_text, impl_type, is_impl, trait_name, until_top_level};
use crate::domain::trees::{all, child, name};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

static UNWRAP: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^(?:Result|Option|io::Result)<(.*)>$"));
static ASSOCIATED: LazyLock<StdBuiltin> = LazyLock::new(|| ascii(r"^Self::(\w+)$"));

/// The fields of the structs of a file, by struct and field name.
pub struct ReceiverTypes {
    fields: BTreeMap<String, BTreeMap<String, String>>,
}

impl ReceiverTypes {
    /// Reads the structs of a file.
    pub fn new(root: &SyntaxNode) -> Self {
        let mut types = Self {
            fields: BTreeMap::new(),
        };
        types.collect(root);
        types
    }

    /// The type of the field `field` of the struct `ty`, or unknown.
    pub fn field_type(&self, ty: &str, field: &str) -> String {
        self.fields
            .get(ty)
            .and_then(|own| own.get(field))
            .cloned()
            .unwrap_or_default()
    }

    fn collect(&mut self, node: &SyntaxNode) {
        if node.kind == "structStruct" || node.kind == "tupleStruct" {
            self.structure(node);
        }
        node.children.iter().for_each(|c| self.collect(c));
    }

    fn structure(&mut self, node: &SyntaxNode) {
        let Some(struct_name) = child(node, "identifier") else {
            return;
        };
        let mut own = BTreeMap::new();
        for field in all(node, "structField") {
            if let Some(field_name) = child(field, "identifier") {
                own.insert(name(field_name), declared(field));
            }
        }
        for (index, field) in all(node, "tupleField").into_iter().enumerate() {
            own.insert(index.to_string(), declared(field));
        }
        self.fields.insert(name(struct_name), own);
    }
}

/// The return types and associated types of a file.
pub struct ReturnTypes {
    returns: BTreeMap<String, String>,
    aliases: BTreeMap<String, String>,
    clashing: BTreeSet<String>,
}

impl ReturnTypes {
    /// Reads the functions and associated types of a file.
    pub fn new(root: &SyntaxNode) -> Self {
        let mut types = Self {
            returns: BTreeMap::new(),
            aliases: BTreeMap::new(),
            clashing: BTreeSet::new(),
        };
        types.collect(root, "");
        types
    }

    /// The written type that `owner::name` returns with `Result` and `Option` removed, or
    /// unknown. An empty owner names a free function.
    pub fn returned(&self, owner: &str, function: &str) -> String {
        let key = format!("{owner}::{function}");
        match self.returns.get(&key) {
            Some(text) if !self.clashing.contains(&key) => self.resolve(owner, &unwrap(text)),
            _ => UNKNOWN.to_owned(),
        }
    }

    /// The class of the type alias `name` of the file, or of the `Target` that an impl of the file
    /// gives `name` (a `Deref`), or `name` itself.
    pub fn aliased(&self, alias: &str) -> String {
        for key in [format!("::{alias}"), format!("{alias}::Target")] {
            if let Some(target) = self.aliases.get(&key)
                && !self.clashing.contains(&key)
            {
                return classify(target);
            }
        }
        alias.to_owned()
    }

    fn resolve(&self, owner: &str, text: &str) -> String {
        let Some(associated) = ASSOCIATED.captures(text) else {
            return text.to_owned();
        };
        let key = format!("{owner}::{}", &associated[1]);
        match self.aliases.get(&key) {
            Some(target) if !self.clashing.contains(&key) => target.clone(),
            _ => UNKNOWN.to_owned(),
        }
    }

    fn collect(&mut self, node: &SyntaxNode, outer: &str) {
        let mut inner = outer.to_owned();
        if is_impl(node) {
            inner = impl_type(node);
        } else if node.kind == "trait_" {
            inner = trait_name(node, outer);
        } else if node.kind == "function_" {
            let text = child(node, "functionReturnType").map_or_else(String::new, declared_text);
            self.declare(false, node, outer, text);
        } else if node.kind == "typeAlias" {
            self.declare(true, node, outer, declared_text(node));
        }
        node.children.iter().for_each(|c| self.collect(c, &inner));
    }

    fn declare(&mut self, alias: bool, node: &SyntaxNode, owner: &str, text: String) {
        let Some(declared_name) = child(node, "identifier") else {
            return;
        };
        let key = format!("{owner}::{}", name(declared_name));
        let into = if alias { &mut self.aliases } else { &mut self.returns };
        match into.get(&key) {
            Some(before) if *before != text => {
                self.clashing.insert(key);
            }
            Some(_) => {}
            None => {
                into.insert(key, text);
            }
        }
    }
}

fn unwrap(text: &str) -> String {
    UNWRAP.captures(text).map_or_else(
        || text.to_owned(),
        |wrapped| until_top_level(&wrapped[1], ',').to_owned(),
    )
}
