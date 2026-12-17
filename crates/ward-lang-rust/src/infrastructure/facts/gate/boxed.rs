//! A `Box<T>` parameter that the function only reads through: every mention of it dereferences
//! it, reads a field through it or calls a method on the value inside, so none moves or borrows the
//! box itself and the function could take the value.
use super::{BOXED_LOCAL, Notes};
use crate::infrastructure::facts::usage::{bindings, captured_in_text, is_library, local_path, name_of, plain, spelled};
use ra_ap_hir::{self as hir, Adjust, PathResolution};
use ra_ap_ide_db::famous_defs::FamousDefs;
use ra_ap_syntax::ast::{HasName, UnaryOp};
use ra_ap_syntax::{AstNode, SyntaxKind, ast};

/// The size above which Clippy's default takes a box to be there to keep the value off the stack.
const LARGE_BOX_BYTES: u64 = 200;

pub(super) fn in_function(notes: &mut Notes, function: &ast::Fn) {
    let Some(body) = function.body() else { return };
    if function.abi().is_some() || !owned_by_a_plain_item(function) {
        return;
    }
    let Some(parameters) = function.param_list() else { return };
    for parameter in parameters.params() {
        if names_box(&parameter) && let Some(ast::Pat::IdentPat(pattern)) = parameter.pat() && plain(&pattern) && let Some(name) = pattern.name() && is_read_through(notes, &pattern, &body) && boxes_a_small_sized_value(notes, &pattern) {
            notes.note(name.syntax().text_range(), BOXED_LOCAL);
        }
    }
}

/// Whether the parameter's written type ends in `Box`, the cheap test that spares the analyzer most parameters.
fn names_box(parameter: &ast::Param) -> bool {
    let Some(ast::Type::PathType(written)) = parameter.ty() else { return false };
    written.path().and_then(|path| path.segment()).and_then(|segment| segment.name_ref()).is_some_and(|name| name.text() == "Box")
}

/// Whether the function stands where its signature is the author's to change: not in a trait
/// (declaration or implementation) and not inside another function.
fn owned_by_a_plain_item(function: &ast::Fn) -> bool {
    !function.syntax().ancestors().skip(1).any(|up| ast::Trait::can_cast(up.kind()) || ast::Fn::can_cast(up.kind()) || ast::Impl::cast(up).is_some_and(|block| block.trait_().is_some()))
}

/// Whether the parameter is a box of one value, a standard `Box<T>` on the global allocator.
fn boxes_a_small_sized_value(notes: &Notes, pattern: &ast::IdentPat) -> bool {
    let Some(ty) = notes.sema.to_def(pattern).map(|local| local.ty(notes.db)) else { return false };
    let is_box = ty.as_adt().is_some_and(|adt| adt.name(notes.db).as_str() == "Box" && is_library(notes.db, adt.module(notes.db).krate(notes.db)));
    let arguments: Vec<_> = ty.type_arguments().collect();
    let global = |allocator: &hir::Type<'_>| allocator.as_adt().is_some_and(|adt| adt.name(notes.db).as_str() == "Global" && is_library(notes.db, adt.module(notes.db).krate(notes.db)));
    let ([held] | [held, _]) = arguments.as_slice() else { return false };
    if arguments.get(1).is_some_and(|allocator| !global(allocator)) {
        return false;
    }
    let Some(krate) = notes.sema.scope(pattern.syntax()).map(|scope| scope.module().krate(notes.db)) else { return false };
    let sized = FamousDefs(notes.sema, krate).core_marker_Sized().is_some_and(|sized| held.impls_trait(notes.db, sized, &[]));
    // a value whose size is unknown (a type parameter) is left alone, since a large one is boxed on purpose
    let small = held.layout(notes.db).is_ok_and(|layout| layout.size() <= LARGE_BOX_BYTES);
    is_box && !held.contains_unknown() && held.as_dyn_trait().is_none() && held.as_impl_traits(notes.db).is_none() && sized && small
}

/// Whether every mention of the parameter in the body is one that goes through the box.
fn is_read_through(notes: &Notes, pattern: &ast::IdentPat, body: &ast::BlockExpr) -> bool {
    let name = name_of(pattern);
    let Some(own) = notes.sema.to_def(pattern) else { return false };
    if captured_in_text(body.syntax(), &name) || !bindings(body.syntax(), &name).is_empty() {
        return false;
    }
    spelled(body.syntax(), &name).iter().all(|token| {
        let Some(path) = local_path(token) else { return false };
        let named = path.path().and_then(|written| notes.sema.resolve_path(&written));
        matches!(named, Some(PathResolution::Local(found)) if found == own) && !in_a_capture(&path, body) && goes_through(notes, &path)
    })
}

/// Whether the mention is inside a closure or an `async` block, which may take the box itself.
fn in_a_capture(path: &ast::PathExpr, body: &ast::BlockExpr) -> bool {
    path.syntax().ancestors().take_while(|up| up != body.syntax()).any(|up| {
        up.kind() == SyntaxKind::CLOSURE_EXPR || ast::BlockExpr::cast(up).is_some_and(|block| block.async_token().is_some())
    })
}

/// `*b`, `b.field` and `b.method()` where the method is found on the value inside the box.
fn goes_through(notes: &Notes, path: &ast::PathExpr) -> bool {
    let Some(parent) = path.syntax().parent() else { return false };
    if let Some(prefix) = ast::PrefixExpr::cast(parent.clone()) {
        return prefix.op_kind() == Some(UnaryOp::Deref);
    }
    if let Some(field) = ast::FieldExpr::cast(parent.clone()) {
        return field.expr().is_some_and(|base| base.syntax() == path.syntax());
    }
    let Some(call) = ast::MethodCallExpr::cast(parent) else { return false };
    let receiver = ast::Expr::PathExpr(path.clone());
    call.receiver().is_some_and(|found| found.syntax() == path.syntax())
        && notes.sema.expr_adjustments(&receiver).is_some_and(|adjustments| matches!(adjustments.first().map(|first| first.kind), Some(Adjust::Deref(_))))
}
