//! Which types have no value (#1278): the never type and an enum with no variant.
use ra_ap_hir::{self as hir, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxNode, ast};

/// The note a dereference carries when the type it reads has no value.
pub(super) const NOTE: &str = "deref:uninhabited";

/// The note the returned type of a function carries when it is a reference to a type with no value.
pub(super) const RETURN_NOTE: &str = "return:uninhabited-reference";

/// Whether the type has no value. A struct or tuple that holds such a type is not looked into, so
/// it is taken as inhabited.
pub(super) fn is_uninhabited(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    ty.is_never() || matches!(ty.as_adt(), Some(hir::Adt::Enum(declared)) if declared.variants(db).is_empty())
}

/// The written return type of a function with a body when the function returns a reference to a
/// type that has no value.
pub(super) fn returned_reference(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, function: &ast::Fn) -> Option<SyntaxNode> {
    let written = function.ret_type()?.ty()?;
    function.body()?;
    let (held, _) = sema.to_def(function)?.ret_type(db).as_reference()?;
    is_uninhabited(db, &held).then(|| written.syntax().clone())
}
