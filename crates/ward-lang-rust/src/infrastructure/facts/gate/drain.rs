//! A `for` loop that drains a whole collection that nothing reads afterwards, which could take the
//! collection by value instead. Every condition is one that keeps the rewritten loop compiling and
//! meaning the same: an owned standard collection held by a local of the body the loop is in, run
//! once, and never named again.
use super::{ITER_WITH_DRAIN, Notes};
use crate::infrastructure::facts::usage::{captured_names, is_library, local_path, method_name, receiver_of};
use ra_ap_hir::{self as hir, PathResolution};
use ra_ap_syntax::ast::{HasArgList, HasName, RangeItem};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, TextSize, ast};

/// Notes `for _ in local.drain(..)` (`local.drain()` for a `BinaryHeap`) where iterating `local` by
/// value does the same.
pub(super) fn drain_loop(notes: &mut Notes, expression: &ast::ForExpr) {
    let Some(ast::Expr::MethodCallExpr(call)) = expression.iterable() else { return };
    if method_name(&call) != "drain" {
        return;
    }
    let Some(local) = receiver_local(notes, &call) else { return };
    if !drains_everything(notes, &call, local) {
        return;
    }
    let Some(binding) = binding_of(notes, local) else { return };
    let Some(owner) = owner_of(&binding) else { return };
    let name = binding.name().map(|name| name.text().to_string()).unwrap_or_default();
    if runs_once(expression.syntax(), &owner) && left_alone(&owner, expression.syntax(), &name) {
        // The loop is reported from its `for`, after a label or an attribute.
        let start = expression.for_token().map_or_else(|| expression.syntax().text_range().start(), |word| word.text_range().start());
        notes.note(TextRange::new(start, expression.syntax().text_range().end()), ITER_WITH_DRAIN);
    } else {
        log::debug!("event=rust_gate_iter_with_drain decided=silent reason=still-used");
    }
}

/// The local the receiver is a plain name of.
fn receiver_local<'db>(notes: &Notes<'db>, call: &ast::MethodCallExpr) -> Option<hir::Local<'db>> {
    let Some(ast::Expr::PathExpr(receiver)) = call.receiver() else { return None };
    match notes.sema.resolve_path(&receiver.path()?)? {
        PathResolution::Local(local) => Some(local),
        _ => None,
    }
}

/// Whether the local holds a standard `Vec`, `VecDeque` or `BinaryHeap` itself (no reference and
/// no guard), and the call takes all of its items.
fn drains_everything<'db>(notes: &Notes<'db>, call: &ast::MethodCallExpr, local: hir::Local<'db>) -> bool {
    let Some(adt) = local.ty(notes.db).as_adt().filter(|adt| is_library(notes.db, adt.module(notes.db).krate(notes.db))) else { return false };
    let arguments: Vec<ast::Expr> = call.arg_list().map(|list| list.args().collect()).unwrap_or_default();
    match (adt.name(notes.db).as_str(), arguments.as_slice()) {
        ("BinaryHeap", []) => true,
        ("Vec" | "VecDeque", [ast::Expr::RangeExpr(range)]) => range.start().is_none() && range.end().is_none(),
        _ => false,
    }
}

/// The one pattern that declares the local, when it binds by value.
fn binding_of<'db>(notes: &Notes<'db>, local: hir::Local<'db>) -> Option<ast::IdentPat> {
    let mut sources = local.sources(notes.db);
    if sources.len() != 1 {
        return None;
    }
    let binding = sources.pop()?.into_ident_pat()?;
    let binding = notes.sema.original_ast_node(binding)?;
    (binding.ref_token().is_none()).then_some(binding)
}

/// What the local lives in: the block of its `let`, or the function or closure of its parameter.
fn owner_of(binding: &ast::IdentPat) -> Option<SyntaxNode> {
    let declaring = binding.syntax().ancestors().skip(1).find(|up| !ast::Pat::can_cast(up.kind()) && up.kind() != SyntaxKind::RECORD_PAT_FIELD && up.kind() != SyntaxKind::RECORD_PAT_FIELD_LIST)?;
    match declaring.kind() {
        SyntaxKind::LET_STMT => declaring.parent(),
        SyntaxKind::PARAM => declaring.ancestors().find(|up| matches!(up.kind(), SyntaxKind::FN | SyntaxKind::CLOSURE_EXPR)),
        _ => None,
    }
}

/// Whether the loop runs at most once for each value the local is given: no loop, closure, `async`
/// block or other body lies between it and what declares the local.
fn runs_once(expression: &SyntaxNode, owner: &SyntaxNode) -> bool {
    let repeats = |node: &SyntaxNode| {
        matches!(node.kind(), SyntaxKind::LOOP_EXPR | SyntaxKind::WHILE_EXPR | SyntaxKind::FOR_EXPR | SyntaxKind::CLOSURE_EXPR | SyntaxKind::FN)
            || ast::BlockExpr::cast(node.clone()).is_some_and(|block| block.async_token().is_some() || block.const_token().is_some())
    };
    expression.ancestors().skip(1).take_while(|up| up != owner).all(|up| !repeats(&up)) && expression.ancestors().any(|up| &up == owner)
}

/// Whether nothing after the loop names the local, in code, in a macro or in a format string, and
/// nothing before it takes a raw pointer into it, which would outlive the storage the move frees.
fn left_alone(owner: &SyntaxNode, expression: &SyntaxNode, name: &str) -> bool {
    let end: TextSize = expression.text_range().end();
    owner.descendants_with_tokens().filter_map(|element| element.into_token()).all(|token| match token.kind() {
        SyntaxKind::IDENT if token.text() == name => token.text_range().start() < end && !takes_pointer(&token),
        SyntaxKind::STRING => token.text_range().start() < end || !captured_names(token.text()).iter().any(|captured| captured == name),
        _ => true,
    })
}

fn takes_pointer(token: &ra_ap_syntax::SyntaxToken) -> bool {
    local_path(token).and_then(|path| receiver_of(&path)).is_some_and(|call| matches!(method_name(&call).as_str(), "as_ptr" | "as_mut_ptr" | "as_slices" | "as_mut_slices"))
}
