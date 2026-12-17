//! Which types have no value (#1278): the never type, an enum with no variant or whose variants all
//! hold such a type, and a struct or tuple with a field of such a type.
use ra_ap_hir::{self as hir, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

/// The note a dereference carries when the type it reads has no value.
pub(super) const NOTE: &str = "deref:uninhabited";

/// The note the returned type of a function carries when it is a reference to a type with no value.
pub(super) const RETURN_NOTE: &str = "return:uninhabited-reference";

/// How many levels of fields are looked into before a type is taken as inhabited.
const DEPTH: usize = 6;

/// Whether the type has no value: the never type, an enum with no variant or only variants that hold
/// such a type, and a struct or tuple with a field of such a type. A field whose type names a type
/// parameter is taken as inhabited.
pub(super) fn is_uninhabited(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    uninhabited_within(db, ty, 0)
}

fn uninhabited_within(db: &RootDatabase, ty: &hir::Type<'_>, depth: usize) -> bool {
    if ty.is_never() {
        return true;
    }
    if depth >= DEPTH || ty.contains_unknown() {
        return false;
    }
    let holds_none = |fields: Vec<hir::Field>| fields.iter().any(|field| uninhabited_within(db, &field.ty(db), depth + 1));
    match ty.as_adt() {
        Some(hir::Adt::Enum(declared)) => declared.variants(db).into_iter().all(|variant| holds_none(variant.fields(db))),
        Some(hir::Adt::Struct(declared)) => holds_none(declared.fields(db)),
        _ => ty.tuple_fields(db).iter().any(|field| uninhabited_within(db, field, depth + 1)),
    }
}

/// The written return type of a function with a body when the function returns a reference to a
/// type that has no value.
pub(super) fn returned_reference(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, function: &ast::Fn) -> Option<SyntaxNode> {
    let written = function.ret_type()?.ty()?;
    function.body()?;
    let (held, _) = sema.to_def(function)?.ret_type(db).as_reference()?;
    is_uninhabited(db, &held).then(|| written.syntax().clone())
}
