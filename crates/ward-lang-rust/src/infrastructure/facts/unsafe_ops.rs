//! How many operations that need `unsafe` an `unsafe` block holds (#1278): a call of an unsafe
//! function or method, a dereference of a raw pointer, a use of a `static mut` and a read of a
//! `union` field. A block inside the block counts for itself. A macro call counts the operations of
//! its arguments, read in the expansion where they map back to the call, and nothing of what the
//! macro itself adds.
use ra_ap_hir::{Adt, FileRange, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, WalkEvent, ast};

/// How many levels of macro expansion are followed.
const MAX_EXPANSION_DEPTH: usize = 4;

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
        if let Some(call) = ast::MacroCall::cast(node.clone()).filter(|_| node != *block.syntax()) {
            total += sema.original_range_opt(call.syntax()).map_or(0, |home| in_macro(sema, db, &call, home, 0));
            walk.skip_subtree();
        } else if node != *block.syntax() && ast::BlockExpr::cast(node.clone()).is_some_and(|inner| inner.unsafe_token().is_some()) {
            walk.skip_subtree();
        } else if ast::Expr::cast(node).is_some_and(|expr| needs_unsafe(sema, db, &expr)) {
            total += 1;
        }
    }
    total
}

/// The operations in the arguments of a macro call: the nodes of its expansion that the source
/// spells inside the call, and so not those the macro adds.
fn in_macro(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MacroCall, home: FileRange, depth: usize) -> usize {
    let Some(expanded) = sema.expand_macro_call(call) else { return 0 };
    if depth >= MAX_EXPANSION_DEPTH {
        return 0;
    }
    let mut total = 0;
    let mut walk = expanded.value.preorder();
    while let Some(event) = walk.next() {
        let WalkEvent::Enter(node) = event else { continue };
        if let Some(inner) = ast::MacroCall::cast(node.clone()) {
            total += in_macro(sema, db, &inner, home, depth + 1);
            walk.skip_subtree();
        } else if ast::BlockExpr::cast(node.clone()).is_some_and(|inner| inner.unsafe_token().is_some()) {
            walk.skip_subtree();
        } else if let Some(expr) = ast::Expr::cast(node.clone()) {
            let spelled_in_call = sema.original_range_opt(&node).is_some_and(|spelled| spelled.file_id == home.file_id && home.range.contains_range(spelled.range));
            total += usize::from(spelled_in_call && needs_unsafe(sema, db, &expr));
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
        ast::Expr::FieldExpr(field) => reads_union_field(sema, field),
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

/// A field of a `union` that is read or borrowed; a plain assignment to it and a raw borrow of it need no `unsafe`.
fn reads_union_field(sema: &Semantics<'_, RootDatabase>, field: &ast::FieldExpr) -> bool {
    let held = field.expr().and_then(|base| sema.type_of_expr(&base)).map(|info| info.original.strip_references());
    if !held.is_some_and(|ty| matches!(ty.as_adt(), Some(Adt::Union(_)))) {
        return false;
    }
    let Some(parent) = field.syntax().parent() else { return true };
    if let Some(operation) = ast::BinExpr::cast(parent.clone()) {
        let assigned = matches!(operation.op_kind(), Some(ast::BinaryOp::Assignment { op: None })) && operation.lhs().is_some_and(|lhs| lhs.syntax() == field.syntax());
        return !assigned;
    }
    !ast::RefExpr::cast(parent).is_some_and(|borrow| borrow.raw_token().is_some())
}
