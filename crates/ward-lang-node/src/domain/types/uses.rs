//! The references to each binding of one file, indexed once. A long file asks for the uses of a
//! name at every use of it, so a scan of all references each time grows with the square of the file.

use std::cell::OnceCell;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::scope::{Binding, NameReference, ReferenceAccess, UnitScopes};

/// The references that resolve to one binding.
#[derive(Default)]
pub struct Uses<'t> {
    in_order: Vec<&'t NameReference>,
    by_start: Vec<&'t NameReference>,
    assigned: bool,
    /// Places in `in_order`, not references: a cell of references would tie the lifetime of the
    /// whole model down.
    testing: OnceCell<Vec<usize>>,
}

impl<'t> Uses<'t> {
    /// The references that lie inside `span`.
    pub fn within<'a>(&'a self, span: &'a Span) -> impl Iterator<Item = &'t NameReference> + 'a {
        let first = self.by_start.partition_point(|reference| reference.span.start_offset() < span.start_offset());
        self.by_start[first..]
            .iter()
            .copied()
            .take_while(|reference| reference.span.start_offset() <= span.end_offset())
            .filter(|reference| reference.span.end_offset() <= span.end_offset())
    }

    /// Whether the name is written anywhere but where it is declared.
    pub const fn assigned(&self) -> bool {
        self.assigned
    }

    /// The references that `test` accepts, in source order. `test` must depend on the tree alone:
    /// it is asked once for each reference, whoever asks later.
    pub fn testing<'a>(&'a self, test: impl Fn(&NameReference) -> bool) -> impl Iterator<Item = &'t NameReference> + 'a {
        let places = self.testing.get_or_init(|| (0..self.in_order.len()).filter(|&at| test(self.in_order[at])).collect());
        places.iter().map(|&at| self.in_order[at])
    }
}

/// The uses of every binding of a file, by the whole binding.
#[derive(Default)]
pub struct BindingUses<'t> {
    uses: HashMap<&'t Binding, Uses<'t>>,
    unused: Uses<'t>,
}

impl<'t> BindingUses<'t> {
    pub fn new(scopes: &'t UnitScopes) -> Self {
        let mut uses: HashMap<&'t Binding, Uses<'t>> = HashMap::new();
        for reference in scopes.references() {
            if let Some(binding) = &reference.resolved {
                let found = uses.entry(binding).or_default();
                found.in_order.push(reference);
                found.assigned |= reference.access == ReferenceAccess::Write && reference.span != binding.declaration;
            }
        }
        for found in uses.values_mut() {
            found.by_start.clone_from(&found.in_order);
            found.by_start.sort_by_key(|reference| reference.span.start_offset());
        }
        Self { uses, unused: Uses::default() }
    }

    pub fn of(&self, binding: &Binding) -> &Uses<'t> {
        self.uses.get(binding).unwrap_or(&self.unused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use ward_analysis_api::domain::scope::BindingKind;

    const TEXT: &str = "let a; a = 1; f(a); a";

    fn span(from: usize, to: usize) -> Span {
        Span::from_byte_range(TEXT, from..to).expect("span")
    }

    fn binding(scope: usize) -> Binding {
        Binding { name: "a".to_owned(), kind: BindingKind::Variable, declaration: span(4, 5), visible_from: 4, flags: BTreeSet::new(), scope, origin: None }
    }

    fn used(at: usize, access: ReferenceAccess) -> NameReference {
        NameReference { name: "a".to_owned(), span: span(at, at + 1), access, scope: 1, resolved: Some(binding(1)), before_declaration: false }
    }

    #[test]
    fn the_uses_of_a_binding_are_found_by_place_and_listed_in_source_order() {
        let scopes = UnitScopes::new(Vec::new(), vec![used(7, ReferenceAccess::Write), used(16, ReferenceAccess::Read), used(20, ReferenceAccess::Read)]);
        let uses = BindingUses::new(&scopes);
        let starts = |found: Vec<&NameReference>| found.iter().map(|reference| reference.span.start_offset()).collect::<Vec<_>>();
        let found = uses.of(&binding(1));
        assert!(found.assigned());
        assert_eq!(starts(found.within(&span(14, 19)).collect()), [16]);
        assert_eq!(starts(found.within(&span(0, TEXT.len())).collect()), [7, 16, 20]);
        assert_eq!(starts(found.testing(|reference| reference.access == ReferenceAccess::Read).collect()), [16, 20]);
        assert!(!uses.of(&binding(2)).assigned(), "another binding of the same name has its own uses");
        assert_eq!(uses.of(&binding(2)).within(&span(0, TEXT.len())).count(), 0);
    }
}
