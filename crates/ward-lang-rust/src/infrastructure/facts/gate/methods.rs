//! `chunks_exact` of a slice with a fixed size, and an inherent `to_string` beside `Display`.
use super::msrv::Minimum;
use super::{CHUNKS_EXACT, DISPLAY_SHADOW, Notes};
use crate::infrastructure::facts::usage::{is_library, method_name};
use ra_ap_hir::{AsAssocItem, AssocItemContainer, ModuleDef, PathResolution};
use ra_ap_ide_db::famous_defs::FamousDefs;
use ra_ap_syntax::ast::{HasArgList, LiteralKind};
use ra_ap_syntax::{AstNode, ast};

/// The minor version of Rust 1 that has `as_chunks`.
const AS_CHUNKS_MINOR: u32 = 88;

/// `slice.chunks_exact(4)` and `slice.chunks_exact_mut(4)` where the standard slice method is
/// called with a size that is a literal or a constant of the project, above zero, in a package
/// whose minimum Rust version has `as_chunks` (1.88).
pub(super) fn chunks_exact(notes: &mut Notes, call: &ast::MethodCallExpr, minimum: Minimum) {
    if !matches!(method_name(call).as_str(), "chunks_exact" | "chunks_exact_mut") || !minimum.allows(1, AS_CHUNKS_MINOR) {
        return;
    }
    let arguments: Vec<ast::Expr> = call.arg_list().map(|list| list.args().collect()).unwrap_or_default();
    let [size] = arguments.as_slice() else { return };
    if fixed_size(notes, size).is_none_or(|size| size == 0) || !is_slice_method(notes, call) {
        log::debug!("event=rust_gate_chunks_exact decided=silent");
        return;
    }
    notes.note(call.syntax().text_range(), CHUNKS_EXACT);
}

/// The size an expression spells when it is a number or a constant that evaluates to one.
fn fixed_size(notes: &Notes, size: &ast::Expr) -> Option<u128> {
    match size {
        ast::Expr::Literal(literal) => match literal.kind() {
            LiteralKind::IntNumber(number) => number.value().ok(),
            _ => None,
        },
        ast::Expr::PathExpr(path) => {
            let Some(PathResolution::Def(ModuleDef::Const(constant))) = notes.sema.resolve_path(&path.path()?) else { return None };
            let krate = constant.module(notes.db).krate(notes.db);
            constant.eval(notes.db).ok()?.render(notes.db, krate.to_display_target(notes.db)).trim().parse().ok()
        }
        _ => None,
    }
}

/// Whether the call reaches the inherent method of the standard library's slice type.
fn is_slice_method(notes: &Notes, call: &ast::MethodCallExpr) -> bool {
    let Some(function) = notes.sema.resolve_method_call(call) else { return false };
    let Some(AssocItemContainer::Impl(block)) = function.as_assoc_item(notes.db).map(|item| item.container(notes.db)) else { return false };
    block.self_ty(notes.db).is_slice() && is_library(notes.db, block.module(notes.db).krate(notes.db))
}

/// An inherent `fn to_string(&self) -> String` of a type that implements the standard library's
/// `Display`, which the method hides from the code that calls `to_string` on the type.
pub(super) fn display_shadow(notes: &mut Notes, implementation: &ast::Impl) {
    if implementation.trait_().is_some() {
        return;
    }
    let Some(list) = implementation.assoc_item_list() else { return };
    let shadows = list.assoc_items().filter_map(|item| match item {
        ast::AssocItem::Fn(function) => Some(function),
        _ => None,
    });
    if !shadows.into_iter().any(|function| is_string_method(notes, &function)) {
        return;
    }
    let Some(self_type) = implementation.self_ty().and_then(|written| notes.sema.resolve_type(&written)) else { return };
    let Some(krate) = notes.sema.scope(implementation.syntax()).map(|scope| scope.module().krate(notes.db)) else { return };
    let display = FamousDefs(notes.sema, krate).core_fmt_Display();
    if !self_type.contains_unknown() && self_type.as_adt().is_some() && display.is_some_and(|display| self_type.impls_trait(notes.db, display, &[])) {
        notes.note(implementation.syntax().text_range(), DISPLAY_SHADOW);
    } else {
        log::debug!("event=rust_gate_display_shadow decided=silent");
    }
}

/// `fn to_string(&self) -> String`: a shared `self` and nothing else, no generics, and the
/// standard `String` returned.
fn is_string_method(notes: &Notes, function: &ast::Fn) -> bool {
    use ra_ap_syntax::ast::{HasGenericParams, HasName};
    let named = function.name().is_some_and(|name| name.text() == "to_string");
    let Some(parameters) = function.param_list() else { return false };
    let shared = parameters.self_param().is_some_and(|param| param.amp_token().is_some() && param.mut_token().is_none() && param.ty().is_none());
    let plain = parameters.params().next().is_none() && function.generic_param_list().is_none();
    let returns = function.ret_type().and_then(|ret| ret.ty()).and_then(|written| notes.sema.resolve_type(&written));
    let string = returns.and_then(|ty| ty.as_adt()).is_some_and(|adt| adt.name(notes.db).as_str() == "String" && is_library(notes.db, adt.module(notes.db).krate(notes.db)));
    named && shared && plain && string
}
