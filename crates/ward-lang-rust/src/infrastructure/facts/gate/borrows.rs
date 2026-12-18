//! `f(&x)` where `f` takes a generic parameter by value and `x` itself satisfies every bound of the
//! parameter, so that `f(x)` does the same. Everything the decision rests on is checked or the call
//! is left alone: the parameter appears once in the signature and has only plain trait bounds
//! (closed over concrete types), the callee is a function the analyzer resolves with its source,
//! and the borrowed value is a temporary, a `Copy` value, or a local that nothing else mentions.
use super::{GENERIC_BORROW, GENERIC_TO_OWNED, Notes};
use crate::infrastructure::facts::usage::{bindings, captured_in_text, local_path, plain, repeated_between, spelled};
use ra_ap_hir::{self as hir, PathResolution};
use ra_ap_ide_db::famous_defs::FamousDefs;
use ra_ap_syntax::ast::{HasArgList, HasGenericArgs, HasGenericParams, HasName, HasTypeBounds, UnaryOp};
use ra_ap_syntax::{AstNode, SyntaxNode, SyntaxToken, ast};

/// The arguments of a call, when one of them is a borrow or an owning conversion, which are the
/// only shapes that are read.
fn borrowing_arguments(list: Option<ast::ArgList>) -> Option<Vec<ast::Expr>> {
    let arguments: Vec<ast::Expr> = list?.args().collect();
    arguments.iter().any(|argument| matches!(argument, ast::Expr::RefExpr(_) | ast::Expr::MethodCallExpr(_))).then_some(arguments)
}

pub(super) fn method_call(notes: &mut Notes, call: &ast::MethodCallExpr) {
    let Some(arguments) = borrowing_arguments(call.arg_list()) else { return };
    let Some(function) = notes.sema.resolve_method_call(call) else { return };
    if call.generic_arg_list().is_some() {
        return;
    }
    check_arguments(notes, call.syntax(), function, &arguments);
}

pub(super) fn call(notes: &mut Notes, call: &ast::CallExpr) {
    let Some(arguments) = borrowing_arguments(call.arg_list()) else { return };
    let Some(ast::Expr::PathExpr(callee)) = call.expr() else { return };
    let Some(path) = callee.path() else { return };
    if path.segments().any(|segment| segment.generic_arg_list().is_some()) {
        return;
    }
    let Some(PathResolution::Def(hir::ModuleDef::Function(function))) = notes.sema.resolve_path(&path) else { return };
    if function.self_param(notes.db).is_some() {
        return;
    }
    check_arguments(notes, call.syntax(), function, &arguments);
}

/// Marks each argument `&e` of the call that fits the parameter it is passed to.
fn check_arguments(notes: &mut Notes, call: &SyntaxNode, function: hir::Function, arguments: &[ast::Expr]) {
    let Some(declared) = notes.sema.source(function).map(|source| source.value) else { return };
    let Some(parameters) = declared.param_list().map(|list| list.params().collect::<Vec<_>>()) else { return };
    if parameters.len() != arguments.len() {
        return;
    }
    for (argument, parameter) in arguments.iter().zip(&parameters) {
        match argument {
            ast::Expr::RefExpr(borrow) if fits(notes, call, &declared, parameter, borrow) => notes.note(borrow.syntax().text_range(), GENERIC_BORROW),
            ast::Expr::MethodCallExpr(conversion) if super::owned::fits(notes, call, &declared, parameter, conversion) => notes.note(conversion.syntax().text_range(), GENERIC_TO_OWNED),
            _ => {}
        }
    }
}

fn fits(notes: &Notes, call: &SyntaxNode, declared: &ast::Fn, parameter: &ast::Param, borrow: &ast::RefExpr) -> bool {
    if borrow.mut_token().is_some() || borrow.raw_token().is_some() {
        return false;
    }
    let Some(inner) = borrow.expr() else { return false };
    // `&&x` and `&*x` are reborrows, which the walk leaves alone
    if matches!(&inner, ast::Expr::RefExpr(_)) || matches!(&inner, ast::Expr::PrefixExpr(prefix) if prefix.op_kind() == Some(UnaryOp::Deref)) {
        return false;
    }
    let Some(held) = notes.sema.type_of_expr(&inner).map(|info| info.original) else { return false };
    if held.contains_unknown() || !movable(notes, call, &inner, &held) {
        return false;
    }
    satisfies_bounds(notes, borrow.syntax(), declared, parameter, &held)
}

/// Whether `held` meets every bound of the generic parameter that `parameter` is typed by.
pub(super) fn satisfies_bounds(notes: &Notes, at: &SyntaxNode, declared: &ast::Fn, parameter: &ast::Param, held: &hir::Type<'_>) -> bool {
    let Some(bounds) = bounds_of(declared, parameter) else { return false };
    let Some(krate) = notes.sema.scope(at).map(|scope| scope.module().krate(notes.db)) else { return false };
    let in_scope = names_in_scope(declared);
    let mut sized = true;
    let mut checked = 0;
    for bound in &bounds {
        match bound_holds(notes, held, bound, &in_scope) {
            Some(Verdict::Holds) => checked += 1,
            Some(Verdict::MaybeUnsized) => sized = false,
            None => return false,
        }
    }
    let sized_trait = FamousDefs(notes.sema, krate).core_marker_Sized();
    checked > 0 && (!sized || sized_trait.is_some_and(|known| held.impls_trait(notes.db, known, &[])))
}

enum Verdict {
    Holds,
    MaybeUnsized,
}

/// Whether the borrowed value's type satisfies one bound; none when the bound is not one the walk
/// can read (a lifetime, a binder, a closure form, an associated-type binding, a parameter).
fn bound_holds(notes: &Notes, held: &hir::Type<'_>, bound: &ast::TypeBound, in_scope: &[String]) -> Option<Verdict> {
    let plain_bound = bound.lifetime().is_none()
        && bound.for_binder().is_none()
        && bound.const_token().is_none()
        && bound.async_token().is_none()
        && bound.tilde_token().is_none()
        && bound.use_bound_generic_args().is_none();
    let ast::Type::PathType(written) = bound.ty().filter(|_| plain_bound)? else { return None };
    let path = written.path()?;
    let segment = path.segment()?;
    if segment.parenthesized_arg_list().is_some() {
        return None;
    }
    let Some(PathResolution::Def(hir::ModuleDef::Trait(known))) = notes.sema.resolve_path(&path) else { return None };
    if bound.question_mark_token().is_some() {
        return Some(Verdict::MaybeUnsized);
    }
    let mut args = Vec::new();
    for arg in segment.generic_arg_list().map(|list| list.generic_args().collect::<Vec<_>>()).unwrap_or_default() {
        let ast::GenericArg::TypeArg(written) = arg else { return None };
        let ty = written.ty()?;
        let names_a_parameter = ty.syntax().descendants_with_tokens().filter_map(|element| element.into_token()).any(|token| in_scope.iter().any(|name| token.text() == name.as_str()));
        let resolved = notes.sema.resolve_type(&ty).filter(|resolved| !names_a_parameter && !resolved.contains_unknown())?;
        // the argument is a closed type, so it belongs to no function: types of two functions cannot be joined
        args.push(resolved.instantiate_with_errors(notes.db));
    }
    held.impls_trait(notes.db, known, &args).then_some(Verdict::Holds)
}

/// Whether `inner` can be passed by value where it is borrowed: a temporary, a `Copy` value, or a
/// local of this function that nothing else mentions.
fn movable(notes: &Notes, call: &SyntaxNode, inner: &ast::Expr, held: &hir::Type<'_>) -> bool {
    match place_of(inner) {
        Place::Temporary => true,
        Place::Other => held.is_copy(notes.db),
        Place::Path(path) => held.is_copy(notes.db) || last_use_of_a_local(notes, call, &path),
    }
}

/// What kind of value an expression gives.
enum Place {
    /// A value made by the expression: a call, a literal, a struct literal.
    Temporary,
    /// A bare path, which may name a local.
    Path(ast::PathExpr),
    /// A field or an index of something.
    Other,
}

fn place_of(expr: &ast::Expr) -> Place {
    match expr {
        ast::Expr::PathExpr(path) => Place::Path(path.clone()),
        ast::Expr::FieldExpr(_) | ast::Expr::IndexExpr(_) => Place::Other,
        ast::Expr::ParenExpr(inner) => inner.expr().as_ref().map_or(Place::Other, place_of),
        _ => Place::Temporary,
    }
}

/// Whether `path` names a local of the function, declared by a plain `let` or as a plain parameter,
/// that no other token of the function spells, at a place that runs once.
fn last_use_of_a_local(notes: &Notes, call: &SyntaxNode, path: &ast::PathExpr) -> bool {
    let named = path.path().and_then(|written| notes.sema.resolve_path(&written));
    let (Some(PathResolution::Local(_)), Some(function)) = (named, call.ancestors().find_map(ast::Fn::cast)) else { return false };
    let name = path.syntax().text().to_string();
    let declared = bindings(function.syntax(), &name);
    let [binding] = declared.as_slice() else { return false };
    let scope = match binding.syntax().parent() {
        Some(parent) if ast::LetStmt::can_cast(parent.kind()) => parent.parent(),
        Some(parent) if ast::Param::cast(parent.clone()).is_some_and(|param| param.syntax().parent().and_then(|list| list.parent()).as_ref() == Some(function.syntax())) => function.body().map(|body| body.syntax().clone()),
        _ => None,
    };
    let own = binding.name().map(|found| found.syntax().text_range());
    let mentions: Vec<SyntaxToken> = spelled(function.syntax(), &name);
    let only_this_call = mentions.len() == 2 && mentions.iter().all(|token| Some(token.text_range()) == own || local_path(token).is_some_and(|found| found.syntax() == path.syntax()));
    plain(binding) && !captured_in_text(function.syntax(), &name) && only_this_call && scope.is_some_and(|limit| !repeated_between(call, &limit))
}

/// The bounds of the type parameter that the callee's `parameter` is typed by, when that parameter
/// is a type parameter of the callee (or an `impl Trait`) that no other part of the signature
/// mentions.
pub(super) fn bounds_of(declared: &ast::Fn, parameter: &ast::Param) -> Option<Vec<ast::TypeBound>> {
    match parameter.ty()? {
        ast::Type::ImplTraitType(opaque) => Some(opaque.type_bound_list()?.bounds().collect()),
        ast::Type::PathType(path) => {
            let name = lone_name(&path)?;
            let declaration = declared.generic_param_list()?.generic_params().find_map(|param| match param {
                ast::GenericParam::TypeParam(found) if found.name().is_some_and(|candidate| candidate.text() == name.as_str()) => Some(found),
                _ => None,
            })?;
            let predicates: Vec<ast::WherePred> = declared.where_clause().map(|clause| clause.predicates().collect()).unwrap_or_default();
            let own: Vec<&ast::WherePred> = predicates.iter().filter(|predicate| predicate.for_binder().is_none() && predicate.ty().is_some_and(|ty| ty.syntax().text() == name.as_str())).collect();
            let outside_body = spelled(declared.syntax(), &name).into_iter().filter(|token| !inside_body(token, declared)).count();
            if declaration.default_type().is_some() || outside_body != 2 + own.len() {
                return None;
            }
            let own_bounds = declaration.type_bound_list().into_iter().flat_map(|list| list.bounds());
            Some(own_bounds.chain(own.into_iter().flat_map(|predicate| predicate.type_bound_list().into_iter().flat_map(|list| list.bounds()))).collect())
        }
        _ => None,
    }
}

/// The identifier a type spells when it is a single one with no arguments.
fn lone_name(path: &ast::PathType) -> Option<String> {
    let path = path.path()?;
    let segment = path.segment()?;
    if path.qualifier().is_some() || segment.generic_arg_list().is_some() {
        return None;
    }
    segment.name_ref().map(|name| name.text().to_string())
}

fn inside_body(token: &SyntaxToken, declared: &ast::Fn) -> bool {
    declared.body().is_some_and(|body| body.syntax().text_range().contains_range(token.text_range()))
}

/// The names of the generic parameters in scope of the callee, and `Self`.
fn names_in_scope(declared: &ast::Fn) -> Vec<String> {
    let mut names = vec!["Self".to_owned()];
    for up in declared.syntax().ancestors() {
        let list = ast::Fn::cast(up.clone())
            .and_then(|found| found.generic_param_list())
            .or_else(|| ast::Impl::cast(up.clone()).and_then(|found| found.generic_param_list()))
            .or_else(|| ast::Trait::cast(up).and_then(|found| found.generic_param_list()));
        for param in list.into_iter().flat_map(|list| list.generic_params()) {
            match param {
                ast::GenericParam::TypeParam(found) => names.extend(found.name().map(|name| name.text().to_string())),
                ast::GenericParam::ConstParam(found) => names.extend(found.name().map(|name| name.text().to_string())),
                ast::GenericParam::LifetimeParam(_) => {}
            }
        }
    }
    names
}
