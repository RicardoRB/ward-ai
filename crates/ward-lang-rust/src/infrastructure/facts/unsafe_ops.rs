//! How many operations that need `unsafe` an `unsafe` block holds (#1278): a call of an unsafe
//! function or method, a dereference of a raw pointer and a use of a `static mut`. A block inside
//! the block counts for itself, and so does the text of a macro call, which is not read.
use ra_ap_hir::{ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, WalkEvent, ast};

/// The note an `unsafe` block carries, followed by the count.
pub(super) const NOTE: &str = "unsafe-ops:";

/// Whether `block` is an `unsafe { .. }` block.
pub(super) fn is_unsafe_block(expr: &ast::Expr) -> Option<&ast::BlockExpr> {
    match expr {
        ast::Expr::BlockExpr(block) if block.unsafe_token().is_some() => Some(block),
        _ => None,
    }
}

/// The operations of the innermost block `block` that need `unsafe`.
pub(super) fn count(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, block: &ast::BlockExpr) -> usize {
    let mut total = 0;
    let mut walk = block.syntax().preorder();
    while let Some(event) = walk.next() {
        let WalkEvent::Enter(node) = event else { continue };
        if node != *block.syntax() && (ast::MacroCall::can_cast(node.kind()) || ast::BlockExpr::cast(node.clone()).is_some_and(|inner| inner.unsafe_token().is_some())) {
            walk.skip_subtree();
        } else if ast::Expr::cast(node).is_some_and(|expr| needs_unsafe(sema, db, &expr)) {
            total += 1;
        }
    }
    total
}

fn needs_unsafe(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::CallExpr(call) => callee(sema, call).is_some_and(|function| unsafe_to_call(sema, db, function, call.syntax())),
        ast::Expr::MethodCallExpr(call) => sema.resolve_method_call(call).is_some_and(|function| unsafe_to_call(sema, db, function, call.syntax())),
        ast::Expr::PrefixExpr(prefix) => {
            prefix.op_kind() == Some(ast::UnaryOp::Deref) && prefix.expr().and_then(|inner| sema.type_of_expr(&inner)).is_some_and(|ty| ty.original.as_raw_ptr().is_some())
        }
        ast::Expr::PathExpr(path) => mutable_static(sema, db, path),
        _ => false,
    }
}

fn callee(sema: &Semantics<'_, RootDatabase>, call: &ast::CallExpr) -> Option<ra_ap_hir::Function> {
    let ast::Expr::PathExpr(path) = call.expr()? else { return None };
    match sema.resolve_path(&path.path()?)? {
        PathResolution::Def(ModuleDef::Function(function)) => Some(function),
        _ => None,
    }
}

fn unsafe_to_call(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, function: ra_ap_hir::Function, at: &ra_ap_syntax::SyntaxNode) -> bool {
    sema.scope(at).is_some_and(|scope| function.is_unsafe_to_call(db, None, scope.krate().edition(db)))
}

/// A path to a `static mut` that is not the operand of `&raw`, which needs no `unsafe`.
fn mutable_static(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, path: &ast::PathExpr) -> bool {
    let raw_borrow = path.syntax().parent().and_then(ast::RefExpr::cast).is_some_and(|borrow| borrow.raw_token().is_some());
    let Some(PathResolution::Def(ModuleDef::Static(item))) = path.path().and_then(|written| sema.resolve_path(&written)) else { return false };
    !raw_borrow && item.is_mut(db)
}
