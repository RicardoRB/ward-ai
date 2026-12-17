//! The borrow facts of the lints of #1284: a `&x` of a value that is a shared reference already,
//! which the compiler dereferences at once. The note is read off the adjustments the compiler
//! applies to the borrow, so it holds wherever a reference is expected (an argument, the receiver
//! of a method, a `let` with a type) and never where the borrow of the reference is needed: a
//! reference to a reference that is wanted, a generic parameter, an unsized coercion.
use ra_ap_hir::{Adjust, AutoBorrow, Mutability, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, ast};

/// The note of a borrow that the compiler dereferences right away.
pub(super) const NEEDLESS_BORROW: &str = "borrow:needless";

/// The note of a method call that only reads its receiver: the receiver is borrowed as shared for it.
pub(super) const SHARED_RECEIVER: &str = "receiver:shared";

/// The notes of an expression: of a `&x`, or of the same in parentheses, that is a needless borrow,
/// and of a method call that takes its receiver by shared reference.
pub(super) fn notes(sema: &Semantics<'_, RootDatabase>, expr: &ast::Expr) -> Vec<String> {
    let mut found = Vec::new();
    // The borrow inside parentheses is reported at the parentheses, once.
    let in_parentheses = expr.syntax().parent().is_some_and(|parent| ast::ParenExpr::can_cast(parent.kind()));
    if !in_parentheses && needless_borrow(sema, expr) {
        found.push(NEEDLESS_BORROW.to_owned());
    }
    if let ast::Expr::MethodCallExpr(call) = expr && shared_receiver(sema, call) {
        found.push(SHARED_RECEIVER.to_owned());
    }
    found
}

fn shared_receiver(sema: &Semantics<'_, RootDatabase>, call: &ast::MethodCallExpr) -> bool {
    let adjustments = call.receiver().and_then(|receiver| sema.expr_adjustments(&receiver));
    adjustments.and_then(|steps| steps.last().map(|step| step.kind)).is_some_and(|last| last == Adjust::Borrow(AutoBorrow::Ref(Mutability::Shared)))
}

/// The operand of a shared borrow `&x`, looking through parentheses.
fn borrowed(expr: &ast::Expr) -> Option<ast::Expr> {
    match expr {
        ast::Expr::ParenExpr(inner) => borrowed(&inner.expr()?),
        ast::Expr::RefExpr(borrow) if borrow.mut_token().is_none() && borrow.raw_token().is_none() => borrow.expr(),
        _ => None,
    }
}

/// Whether `expr` is `&x` for an `x` that is a shared reference, and the compiler goes through the
/// borrow and through `x` again to reach what the place expects.
fn needless_borrow(sema: &Semantics<'_, RootDatabase>, expr: &ast::Expr) -> bool {
    let Some(operand) = borrowed(expr) else { return false };
    let Some(held) = sema.type_of_expr(&operand).map(|info| info.original) else { return false };
    if held.contains_unknown() || !matches!(held.as_reference(), Some((_, Mutability::Shared))) {
        return false;
    }
    let Some(adjustments) = sema.expr_adjustments(expr) else { return false };
    let reaches_through = matches!(adjustments.as_slice(), [first, second, ..] if first.kind == Adjust::Deref(None) && second.kind == Adjust::Deref(None));
    reaches_through && adjustments.iter().all(|step| matches!(step.kind, Adjust::Deref(_) | Adjust::Borrow(_)))
}
