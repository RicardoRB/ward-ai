//! `(*p).method()` where `p` is an `Rc`, `Arc` or `Box` and the call `p.method()` reaches the same
//! inherent method: the compiler dereferences the pointer by itself, so the explicit deref says
//! nothing. The method is looked up on the pointer type the way a call would, so a method the
//! pointer has of its own (`Rc::clone`, `Box::leak`) makes the call differ and the walk stays silent.
use super::{AUTO_DEREF_RECEIVER, Notes};
use crate::infrastructure::facts::usage::is_library;
use ra_ap_hir::{AsAssocItem, AssocItemContainer};
use ra_ap_syntax::ast::{HasGenericArgs, UnaryOp};
use ra_ap_syntax::{AstNode, ast};

pub(super) fn receiver(notes: &mut Notes, call: &ast::MethodCallExpr) {
    let Some(ast::Expr::ParenExpr(written)) = call.receiver() else { return };
    let Some(ast::Expr::PrefixExpr(deref)) = written.expr() else { return };
    let Some(pointer) = deref.expr().filter(|_| deref.op_kind() == Some(UnaryOp::Deref)) else { return };
    let Some(held) = notes.sema.type_of_expr(&pointer).map(|info| info.original) else { return };
    let owned = held.as_adt().is_some_and(|adt| is_library(notes.db, adt.module(notes.db).krate(notes.db)) && matches!(adt.name(notes.db).as_str(), "Rc" | "Arc" | "Box"));
    if held.contains_unknown() || !owned || call.generic_arg_list().is_some() {
        return;
    }
    let Some(function) = notes.sema.resolve_method_call(call) else { return };
    let inherent = matches!(function.as_assoc_item(notes.db).map(|item| item.container(notes.db)), Some(AssocItemContainer::Impl(block)) if block.trait_(notes.db).is_none());
    let Some(scope) = notes.sema.scope(call.syntax()) else { return };
    let picked = held.iterate_method_candidates(notes.db, &scope, Some(&function.name(notes.db)), Some);
    if inherent && picked == Some(function) {
        notes.note(written.syntax().text_range(), AUTO_DEREF_RECEIVER);
    }
}
