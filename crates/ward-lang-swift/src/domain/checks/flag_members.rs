//! The methods and properties of the types of the project, inherited ones included.
use super::flag_callers::{Declared, Index, enclosing_type, type_name};
use super::flag_parameter::declared_name;
use super::flag_types::agreed;
use super::trees::{child, children, descendants};
use ward_analysis_api::domain::ir::SyntaxNode;

impl<'a> Index<'a> {
    /// The result of the method of the enclosing type, else of the global function, called `name`.
    pub(super) fn function_result(&self, name: &str, above: &[&SyntaxNode], depth: usize) -> Option<String> {
        if let Some(owner) = enclosing_type(above).and_then(type_name)
            && !self.methods(&owner, name, depth).is_empty()
        {
            return self.method_result(&owner, name, depth);
        }
        agreed(&self.named_functions(name).filter(|declared| declared.owner.is_none()).map(|declared| declared.result.clone()).collect::<Vec<_>>())
    }

    pub(super) fn method_result(&self, owner: &str, name: &str, depth: usize) -> Option<String> {
        agreed(&self.methods(owner, name, depth).iter().map(|declared| declared.result.clone()).collect::<Vec<_>>())
    }

    /// The declarations of method `name` that a value of type `owner` runs: its own, else those
    /// of the nearest types it inherits from. None for a type declared twice.
    pub(super) fn methods(&self, owner: &str, name: &str, depth: usize) -> Vec<&Declared<'a>> {
        if self.declarations.get(owner).is_some_and(|count| *count > 1) {
            return Vec::new();
        }
        let own: Vec<&Declared<'a>> = self.named_functions(name).filter(|declared| declared.owner.as_deref() == Some(owner)).collect();
        let Some(depth) = depth.checked_sub(1).filter(|_| own.is_empty()) else { return own };
        let mut inherited: Vec<&Declared<'a>> = self.supertypes(owner).flat_map(|parent| self.methods(&parent, name, depth)).collect();
        inherited.dedup_by(|a, b| std::ptr::eq(*a, *b));
        inherited
    }

    /// The types that `owner` or one of its extensions lists after its name.
    pub(super) fn supertypes(&self, owner: &str) -> impl Iterator<Item = String> {
        self.types
            .get(owner)
            .into_iter()
            .flatten()
            .filter_map(|node| child(node, "type_inheritance_clause"))
            .flat_map(|clause| descendants(clause, "type_inheritance_item"))
            .filter_map(|item| descendants(item, "type_name").first().and_then(|name| declared_name(name)).map(str::to_owned))
    }

    /// The type of the property `name` of `owner` or of a type it inherits from.
    pub(super) fn property(&self, owner: &str, name: &str, depth: usize) -> Option<String> {
        let mut found = Vec::new();
        for node in self.types.get(owner)? {
            let body = node.children.iter().find(|part| part.kind.ends_with("_body"));
            for member in body.into_iter().flat_map(|body| body.children.iter()) {
                for declaration in children(member, "declaration") {
                    self.bindings(declaration, name, &[node], depth, &mut Vec::new(), &mut found);
                }
            }
        }
        if !found.is_empty() {
            return agreed(&found);
        }
        let depth = depth.checked_sub(1)?;
        agreed(&self.supertypes(owner).filter_map(|parent| self.property(&parent, name, depth).map(Some)).collect::<Vec<_>>())
    }
}
