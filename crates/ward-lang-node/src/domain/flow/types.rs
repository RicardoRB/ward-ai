//! The declared types of one body, as `NodeTypes` reads them from type annotations and `new`
//! initializers. A name resolves to a receiver type only through the file's named imports.

use super::imports::{NodeImports, object_owner};
use super::syntax::leaf_of;
use crate::domain::syntax::{first_of, parts, text};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const MAPS: [&str; 3] = ["Map", "ReadonlyMap", "WeakMap"];

/// The declared types of one body.
pub(super) struct NodeTypes {
    imports: Arc<NodeImports>,
    declared: HashMap<String, String>,
    parameters: HashSet<String>,
    rewritten: Arc<[(Span, String)]>,
}

impl NodeTypes {
    /// The types of a body of a file with `imports`.
    pub(super) fn new(imports: Arc<NodeImports>, rewritten: Arc<[(Span, String)]>) -> Self {
        Self {
            imports,
            rewritten,
            declared: HashMap::new(),
            parameters: HashSet::new(),
        }
    }

    /// Whether `receiver.name` reads a request parameter that a `.param` callback of the file
    /// replaced with a converted value.
    pub(super) fn is_rewritten_param(&self, receiver: &str, name: &str, at: Span) -> bool {
        matches!(receiver, "req.params" | "request.params")
            && self.rewritten.iter().any(|(scope, written)| written == name && scope.start_offset() <= at.start_offset() && at.end_offset() <= scope.end_offset())
    }

    /// Records the `Map`s that the top level of the file declares, so a body reads them as it reads its own.
    pub(super) fn declare_maps(&mut self, names: &HashSet<String>) {
        for name in names {
            self.declared.insert(name.clone(), "Map".to_owned());
        }
    }

    /// Records the type of a parameter from its annotation.
    pub(super) fn declare_parameter(&mut self, name: &str, formal: &SyntaxNode) {
        self.parameters.insert(name.to_owned());
        if let Some(annotation) = first_of(&parts(formal), "typeAnnotation") {
            self.declared.insert(name.to_owned(), type_text(annotation));
        }
    }

    /// Records the type of a variable from its annotation, or else from its `new` class.
    pub(super) fn declare_variable(&mut self, declaration: &SyntaxNode) {
        let Some(name) = leaf_of(declaration) else {
            return;
        };
        if let Some(annotation) = first_of(&parts(declaration), "typeAnnotation") {
            self.declared.insert(text(name), type_text(annotation));
        } else if let Some(written) = new_type(declaration) {
            self.declared.insert(text(name), written);
        }
    }

    /// The receiver type of a qualifier: the import its declared type names, or the module that
    /// the name, or the first segment of a dotted name, is bound to.
    pub(super) fn receiver_type(&self, qualifier: &str) -> Option<String> {
        if qualifier.is_empty() {
            return None;
        }
        let written = self
            .declared
            .get(qualifier)
            .map_or(qualifier, String::as_str);
        object_owner(&self.imports, written)
            .or_else(|| self.imports.type_of(written).map(str::to_owned))
            .or_else(|| self.imports.module_of(root(written)).map(str::to_owned))
    }

    /// Whether the root of a written receiver is a parameter.
    pub(super) fn is_parameter(&self, receiver: &str) -> bool {
        self.parameters.contains(root(receiver))
    }

    /// Whether the name is declared in the body as a `Map`.
    pub(super) fn is_map(&self, name: &str) -> bool {
        if self.parameters.contains(name) {
            return false;
        }
        let written = self.declared.get(name).map_or("", String::as_str);
        let bare = written.find('<').map_or(written, |at| &written[..at]);
        MAPS.contains(&bare)
    }

    /// The module of an unqualified callee that an import or `require()` binds.
    pub(super) fn callee_receiver(&self, name: &str) -> Option<String> {
        self.imports.module_of(name).map(str::to_owned)
    }

    /// The name that a call through a local name calls.
    pub(super) fn callee_name(&self, name: &str) -> String {
        self.imports.called_name(name)
    }
}

fn root(dotted: &str) -> &str {
    dotted.find('.').map_or(dotted, |dot| &dotted[..dot])
}

fn new_type(node: &SyntaxNode) -> Option<String> {
    for child in &node.children {
        if child.kind == "singleExpression" {
            let inner = parts(child);
            if inner.len() >= 2 && text(inner[0]) == "new" {
                return Some(text(inner[1]));
            }
        }
    }
    None
}

fn type_text(annotation: &SyntaxNode) -> String {
    let compact: String = text(annotation)
        .replace(':', "")
        .chars()
        .filter(|character| !matches!(character, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'))
        .collect();
    compact
        .find('<')
        .map_or(compact.clone(), |at| compact[..at].to_owned())
}
