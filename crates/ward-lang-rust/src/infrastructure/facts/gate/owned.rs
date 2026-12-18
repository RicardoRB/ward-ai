//! `f(x.to_string())` where `f` takes a generic parameter by value, `x` is a `&str` or a slice,
//! and `x` itself meets every bound of the parameter: the copy is made for nothing. Only the bounds
//! that name a conversion trait (`AsRef`, `Borrow`) and the marker traits are read, and the
//! rest of the decision is the one of the needless borrow: a parameter that appears once in the
//! signature, closed bounds, a callee the analyzer resolves with its source.
use super::Notes;
use super::borrows::{bounds_of, satisfies_bounds};
use crate::infrastructure::facts::usage::{is_library, no_arguments};
use ra_ap_hir::Mutability;
use ra_ap_syntax::ast::HasGenericArgs;
use ra_ap_syntax::{SyntaxNode, ast};

/// The bounds a copy may be dropped for: the conversions to a borrowed form, and the marker traits.
const CONVERSION_BOUNDS: [&str; 4] = ["AsRef", "Borrow", "Send", "Sync"];

pub(super) fn fits(notes: &Notes, call: &SyntaxNode, declared: &ast::Fn, parameter: &ast::Param, conversion: &ast::MethodCallExpr) -> bool {
    let name = conversion.name_ref().map(|name| name.text().to_string()).unwrap_or_default();
    if !matches!(name.as_str(), "to_owned" | "to_string" | "to_vec") || !no_arguments(conversion) || conversion.generic_arg_list().is_some() {
        return false;
    }
    let Some(receiver) = conversion.receiver() else { return false };
    let Some(held) = notes.sema.type_of_expr(&receiver).map(|info| info.original) else { return false };
    let Some((inner, Mutability::Shared)) = held.as_reference() else { return false };
    let borrowed = if name == "to_vec" { inner.is_slice() } else if name == "to_string" { inner.is_str() } else { inner.is_str() || inner.is_slice() };
    let from_library = notes.sema.resolve_method_call(conversion).is_some_and(|function| is_library(notes.db, function.module(notes.db).krate(notes.db)));
    if held.contains_unknown() || !borrowed || !from_library || !only_conversions(declared, parameter) {
        return false;
    }
    satisfies_bounds(notes, call, declared, parameter, &held)
}

/// Whether every bound of the parameter is one of the conversion and marker traits.
fn only_conversions(declared: &ast::Fn, parameter: &ast::Param) -> bool {
    let Some(bounds) = bounds_of(declared, parameter) else { return false };
    bounds.iter().all(|bound| {
        let named = bound.ty().and_then(|ty| match ty {
            ast::Type::PathType(path) => path.path()?.segment()?.name_ref().map(|name| name.text().to_string()),
            _ => None,
        });
        named.is_some_and(|name| CONVERSION_BOUNDS.contains(&name.as_str()))
    })
}
