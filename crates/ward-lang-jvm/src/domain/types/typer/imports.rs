//! Types the static single imports that name a nested type and nothing else, at the span of the
//! import, for the rules that ask what an import brings in.
use super::{Typed, Typer};
use crate::domain::types::jtype::JType;
use crate::domain::types::model::{JvmClass, STATIC};
use crate::domain::types::scope::binary_of;
use crate::domain::types::syntax::{child, children, has_token, text};
use std::collections::{HashSet, VecDeque};
use ward_analysis_api::domain::ir::SyntaxNode;

impl Typer {
    pub(in crate::domain::types) fn note_static_imports(&mut self, tree: &SyntaxNode) {
        for import in children(tree, "importDeclaration") {
            if !has_token(import, "static") || has_token(import, "*") {
                continue;
            }
            let Some(name) = child(import, "qualifiedName").map(text) else {
                continue;
            };
            if let Some(nested) = self.nested_type_only(&name) {
                self.record(import, &Typed::of(JType::class(&nested)));
            }
        }
    }

    /// The binary name of the nested class that `owner.name` imports, when the owner declares it
    /// and neither it nor a supertype has, or may have, a static member of the same name.
    fn nested_type_only(&self, imported: &str) -> Option<String> {
        let (owner, name) = imported.rsplit_once('.')?;
        let exists = |candidate: &str| self.classes.exists(candidate);
        let owner = binary_of(&exists, owner)?;
        let nested = format!("{owner}${name}");
        (self.classes.exists(&nested) && self.has_no_static_member(&owner, name)).then_some(nested)
    }

    /// Whether every class up the chain of `owner` can be read and none has a static `name`.
    fn has_no_static_member(&self, owner: &str, name: &str) -> bool {
        let mut pending = VecDeque::from([JType::class(owner)]);
        let mut seen = HashSet::new();
        while let Some(next) = pending.pop_front() {
            if !seen.insert(next.erased_name().to_owned()) {
                continue;
            }
            let Some(class) = self.classes.find(next.erased_name()) else {
                return false;
            };
            if class.unresolved_supertype || declares_static(&class, name) {
                return false;
            }
            pending.extend(self.classes.direct_supertypes(&next));
        }
        true
    }
}

/// Whether the class has a static field or method named `name`, or a method of that name whose
/// types did not resolve, which may be static.
fn declares_static(class: &JvmClass, name: &str) -> bool {
    class.fields.iter().any(|f| f.name == name && f.access & STATIC != 0)
        || class.methods.iter().any(|m| m.name == name && m.access & STATIC != 0)
        || class.unresolved.iter().any(|m| m.name == name)
}
