//! The function a call reaches, as Ward's call target (#1276): its declared signature and the notes
//! about it, such as `async` and `must_use`.
use super::{expressions, path_of, type_ref};
use ra_ap_hir::{self as hir, AsAssocItem, AssocItemContainer, HasSource};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::ast::{self, HasAttrs as _};
use ward_analysis_api::domain::types::{CallTarget, TypeRef};

/// The signature of `function` as it is declared, read by the arguments of a call: a path call
/// counts the `self` parameter among them and a method call does not.
pub(super) fn target(db: &RootDatabase, function: hir::Function, path_call: bool) -> CallTarget {
    let params = if path_call { function.assoc_fn_params(db) } else { function.params_without_self(db) };
    let known = |ty: &hir::Type<'_>| type_ref(db, ty).unwrap_or_else(|| TypeRef { name: "_".to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false });
    let mut annotations = Vec::new();
    if function.is_async(db) {
        annotations.push("async".to_owned());
    }
    if must_use(db, function) {
        annotations.push("must_use".to_owned());
    }
    annotations.extend(expressions::generic_notes(db, &params));
    annotations.extend(expressions::trait_note(db, function));
    let declaring_type = match function.as_assoc_item(db).map(|item| item.container(db)) {
        Some(AssocItemContainer::Impl(block)) => type_ref(db, &block.self_ty(db)),
        Some(AssocItemContainer::Trait(owner)) => TypeRef::of(path_of(db, owner.module(db), &owner.name(db))).ok(),
        None => None,
    };
    CallTarget {
        declaring_type,
        name: function.name(db).as_str().to_owned(),
        parameters: params.iter().map(|param| known(param.ty())).collect(),
        return_type: type_ref(db, &function.ret_type(db)),
        is_static: !function.has_self_param(db),
        annotations,
        ..CallTarget::default()
    }
}

/// Whether a call of `function` gives a value that must be used: the function says so, or it
/// returns a type marked `#[must_use]` (`Result` is one), read from the source, the standard
/// library's included.
fn must_use(db: &RootDatabase, function: hir::Function) -> bool {
    let marked = function.source(db).is_some_and(|source| has_must_use(source.value.attrs()));
    marked || returns_must_use(db, &function.ret_type(db))
}

fn returns_must_use(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    let Some(adt) = ty.as_adt() else { return false };
    match adt {
        hir::Adt::Struct(declared) => declared.source(db).is_some_and(|source| has_must_use(source.value.attrs())),
        hir::Adt::Enum(declared) => declared.source(db).is_some_and(|source| has_must_use(source.value.attrs())),
        hir::Adt::Union(declared) => declared.source(db).is_some_and(|source| has_must_use(source.value.attrs())),
    }
}

fn has_must_use(mut attributes: impl Iterator<Item = ast::Attr>) -> bool {
    attributes.any(|attribute| attribute.simple_name().is_some_and(|name| name == "must_use"))
}
