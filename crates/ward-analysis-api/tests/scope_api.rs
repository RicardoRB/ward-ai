//! The queries of `UnitScopes` and the helpers of `ScopeBuilder`.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::scope::{
    BUILTIN_ID, BindingFlag, BindingKind, ClassScopes, MODULE_ID, ReferenceAccess, ScopeBuilder,
    ScopeKind, UnitScopes,
};

fn at(offset: usize) -> Span {
    Span::new(1, offset + 1, 1, offset + 2, offset, offset + 1).unwrap()
}

fn builder() -> ScopeBuilder {
    ScopeBuilder::new(Span::new(1, 1, 9, 1, 0, 100).unwrap(), ClassScopes::Visible)
}

#[test]
fn a_new_builder_has_a_builtin_scope_and_a_module() {
    let unit = builder().build();
    let kinds: Vec<ScopeKind> = unit.scopes().iter().map(|scope| scope.kind).collect();
    assert_eq!(kinds, [ScopeKind::Builtin, ScopeKind::Module]);
    assert_eq!(unit.module().parent, Some(BUILTIN_ID));
    assert!(unit.parent(&unit.scopes()[BUILTIN_ID]).is_none());
    assert_eq!(unit.parent(unit.module()).map(|scope| scope.id), Some(BUILTIN_ID));
    assert_eq!(UnitScopes::empty().scopes().len(), 2);
}

#[test]
fn nearest_declared_and_kind_of_follow_the_open_scopes() {
    let mut b = builder();
    let class = b.open(ScopeKind::Class, at(0));
    let function = b.open(ScopeKind::Function, at(1));
    assert_eq!((b.current(), b.kind_of(function)), (function, ScopeKind::Function));
    assert_eq!(b.nearest(&[ScopeKind::Class]), class);
    assert_eq!(b.nearest(&[ScopeKind::Module]), MODULE_ID);
    assert_eq!(b.nearest(&[ScopeKind::Lambda]), BUILTIN_ID);
    b.declare("x", BindingKind::Variable, at(2), BTreeSet::new());
    b.declare_in(class, "x", BindingKind::Parameter, at(3), BTreeSet::new());
    assert!(b.declares(function, "x") && !b.declares(function, "y"));
    assert_eq!(b.declared(class, "x").map(|binding| binding.kind), Some(BindingKind::Parameter));
    b.close();
    b.close();
    b.close();
    assert_eq!(b.current(), MODULE_ID);
}

#[test]
fn uses_and_unresolved_references_are_listed() {
    let mut b = builder();
    let declared = b.declare("x", BindingKind::Variable, at(1), BTreeSet::from([BindingFlag::Const]));
    b.reference("x", at(5), ReferenceAccess::Read);
    b.reference_in(MODULE_ID, "x", at(3), ReferenceAccess::Write);
    b.reference("y", at(9), ReferenceAccess::Read);
    let unit = b.build();
    let uses: Vec<usize> = unit.uses_of(&declared).iter().map(|use_| use_.span.start_offset()).collect();
    assert_eq!(uses, [3, 5]);
    assert_eq!(unit.unresolved().len(), 1);
    assert_eq!(unit.bindings().len(), 1);
    assert_eq!(unit.uses_of(&unit.bindings()[0].clone()).len(), 2);
    assert_eq!(unit.children(&unit.scopes()[BUILTIN_ID]).len(), 1);
}

#[test]
fn builtins_do_not_replace_a_declared_name_and_bind_the_unresolved() {
    let mut b = builder();
    b.declare("len", BindingKind::Function, at(1), BTreeSet::new());
    b.reference("len", at(5), ReferenceAccess::Read);
    b.reference("range", at(6), ReferenceAccess::Read);
    let unit = b.build();
    let names = BTreeSet::from(["len".to_owned(), "range".to_owned()]);
    let with = unit.with_builtins(&names);
    let kinds: Vec<BindingKind> = with.references().iter().filter_map(|r| r.resolved.as_ref()).map(|b| b.kind).collect();
    assert_eq!(kinds, [BindingKind::Function, BindingKind::Builtin]);
    assert_eq!(with.scopes()[BUILTIN_ID].bindings.len(), 2);
    assert!(with.unresolved().is_empty());
}

#[test]
fn only_open_scopes_make_a_reference_open() {
    let mut b = builder();
    let function = b.open(ScopeKind::Function, at(1));
    b.mark_open(function);
    b.reference("a", at(2), ReferenceAccess::Read);
    b.close();
    b.reference("b", at(3), ReferenceAccess::Read);
    let unit = b.build();
    assert!(unit.is_open(&unit.references()[0]));
    assert!(!unit.is_open(&unit.references()[1]));
}

#[test]
fn a_type_reference_skips_a_value_of_the_same_name_for_an_outer_type() {
    let mut b = builder();
    let imported = b.declare("Item", BindingKind::Import, at(1), BTreeSet::from([BindingFlag::TypeOnly]));
    b.open(ScopeKind::Function, at(2));
    b.declare("Item", BindingKind::Variable, at(3), BTreeSet::new());
    b.type_reference("Item", at(5));
    b.reference("Item", at(7), ReferenceAccess::Read);
    b.close();
    let unit = b.build();
    let uses: Vec<usize> = unit.uses_of(&imported).iter().map(|use_| use_.span.start_offset()).collect();
    assert_eq!(uses, [5], "only the type position reads the import");
}

#[test]
fn a_type_reference_to_a_value_without_a_type_reads_the_value() {
    let mut b = builder();
    let declared = b.declare("fetch", BindingKind::Variable, at(1), BTreeSet::new());
    b.type_reference("fetch", at(5));
    b.type_reference("Missing", at(9));
    let unit = b.build();
    assert_eq!(unit.uses_of(&declared).len(), 1);
    assert_eq!(unit.unresolved().len(), 1);
}

#[test]
fn a_type_reference_resolves_to_each_kind_that_can_be_a_type() {
    for kind in [BindingKind::Class, BindingKind::Type, BindingKind::Import] {
        let mut b = builder();
        b.open(ScopeKind::Function, at(1));
        b.declare("Shape", BindingKind::Parameter, at(2), BTreeSet::new());
        b.close();
        let declared = b.declare("Shape", kind, at(3), BTreeSet::new());
        b.open(ScopeKind::Function, at(4));
        b.declare("Shape", BindingKind::Function, at(5), BTreeSet::new());
        b.type_reference("Shape", at(6));
        b.close();
        let unit = b.build();
        assert_eq!(unit.uses_of(&declared).len(), 1, "{kind:?}");
    }
}
