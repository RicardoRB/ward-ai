//! The format macros whose arguments may be written inside the format string: the standard macro,
//! in a package that has inline captures. The note is at the macro's name; what the arguments are
//! is read from the syntax by the check.
use super::msrv::Captures;
use crate::infrastructure::facts::usage::is_library;
use ra_ap_hir::Semantics;
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, ast};

/// The note of a format macro that may capture its arguments inline.
pub(in crate::infrastructure::facts) const INLINE_CAPTURES: &str = "gate:inline-captures";

/// The standard macros that take a format string.
const MACROS: [&str; 9] = ["format", "print", "println", "eprint", "eprintln", "panic", "format_args", "write", "writeln"];

/// The path of `call`, when it calls a standard format macro whose package may capture inline.
pub(in crate::infrastructure::facts) fn capturing_macro(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MacroCall, captures: Captures) -> Option<ast::Path> {
    let path = call.path()?;
    let name = path.segment()?.name_ref()?;
    let name = name.syntax().text().to_string();
    if !MACROS.contains(&name.as_str()) || !captures.in_macro(&name) {
        return None;
    }
    let standard = sema.resolve_macro_call(call).is_some_and(|found| is_library(db, found.module(db).krate(db)));
    standard.then_some(path)
}
