//! The facts of the last default lints of the external gate (#1283): a slice walked in chunks of a
//! fixed size where the package may use `as_chunks`, a box a function only reads through, a borrow
//! that a generic argument needs not, and a `to_string` that hides the one of `Display`. Each is
//! decided from the syntax of one function and what the analyzer says of the types and the
//! callees, and is given as a note on the place the rule reports. A name or a callee the walk
//! cannot settle leaves the place without a note, so the rules stay silent there.
mod borrows;
mod boxed;
mod deref;
mod drain;
mod format;
mod methods;
mod owned;
pub(super) mod msrv;

pub(super) use format::{INLINE_CAPTURES, capturing_macro};
use super::lines::Lines;
use ra_ap_hir::Semantics;
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxNode, TextRange, ast};
use std::collections::BTreeMap;
use ward_analysis_api::domain::types::UnitTypeFacts;

pub(super) const CHUNKS_EXACT: &str = "gate:chunks-exact";
pub(super) const DISPLAY_SHADOW: &str = "gate:inherent-to-string-shadow-display";
pub(super) const BOXED_LOCAL: &str = "gate:boxed-local";
pub(super) const GENERIC_BORROW: &str = "gate:needless-borrow-for-generic-arg";
pub(super) const GENERIC_TO_OWNED: &str = "gate:unnecessary-to-owned-for-generic-arg";
pub(super) const AUTO_DEREF_RECEIVER: &str = "gate:explicit-auto-deref-receiver";
pub(super) const ITER_WITH_DRAIN: &str = "gate:iter-with-drain";

/// What each reader needs: the semantic model, the lines to place notes by, and the notes so far.
pub(super) struct Notes<'a> {
    pub(super) sema: &'a Semantics<'a, RootDatabase>,
    pub(super) db: &'a RootDatabase,
    lines: &'a Lines<'a>,
    notes: BTreeMap<String, Vec<String>>,
}

impl Notes<'_> {
    pub(super) fn note(&mut self, range: TextRange, note: &str) {
        let bytes = usize::from(range.start())..usize::from(range.end());
        if let Ok(span) = self.lines.span(bytes) {
            self.notes.entry(UnitTypeFacts::key(&span)).or_default().push(note.to_owned());
        }
    }
}

/// The notes of the unit whose lines are `lines`, by the key of the span they are given at.
pub(super) fn read<'a>(sema: &'a Semantics<'a, RootDatabase>, db: &'a RootDatabase, lines: &'a Lines<'a>, root: &SyntaxNode, has_as_chunks: bool) -> BTreeMap<String, Vec<String>> {
    let mut notes = Notes { sema, db, lines, notes: BTreeMap::new() };
    for node in root.descendants() {
        if let Some(call) = ast::MethodCallExpr::cast(node.clone()) {
            methods::chunks_exact(&mut notes, &call, has_as_chunks);
            borrows::method_call(&mut notes, &call);
            deref::receiver(&mut notes, &call);
        } else if let Some(expression) = ast::ForExpr::cast(node.clone()) {
            drain::drain_loop(&mut notes, &expression);
        } else if let Some(call) = ast::CallExpr::cast(node.clone()) {
            borrows::call(&mut notes, &call);
        } else if let Some(implementation) = ast::Impl::cast(node.clone()) {
            methods::display_shadow(&mut notes, &implementation);
        } else if let Some(function) = ast::Fn::cast(node) {
            boxed::in_function(&mut notes, &function);
        }
    }
    notes.notes
}
