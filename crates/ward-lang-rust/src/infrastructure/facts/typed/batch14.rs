//! The notes of the second round of expression lints (#1282, #1281): the alignment of a
//! `pointer.cast::<T>()`, a `to_owned()` of an array or tuple, a `mem::transmute` between types
//! whose layouts are not defined relative to each other, the names a format string captures that
//! are paths, and the parameters a function takes as `&mut` or by value without needing to. Each is
//! a note on the place the rule reports, left out whenever the analyzer does not know every type
//! the answer rests on.
use super::{Reader, is_library};
use crate::infrastructure::facts::{expression_types, usage};
use ra_ap_hir::{self as hir, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::{RootDatabase, defs::Definition, search::FileReferenceNode};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, ast, ast::HasArgList as _, ast::HasName as _};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::UnitTypeFacts;

pub(super) const IMPLICIT_CLONE_AGGREGATE: &str = "implicit-clone:aggregate";
pub(super) const TRANSMUTE: &str = "transmute:undefined-repr";
pub(super) const PASS_BY_REF_MUT: &str = "needless-pass:ref-mut";
pub(super) const PASS_BY_VALUE: &str = "needless-pass:by-value";
pub(super) const CAPTURED_PATH: &str = "captured-path:";

/// The macros whose first string is a format string.
const FORMATTING: [&str; 11] = ["format", "print", "println", "eprint", "eprintln", "panic", "unreachable", "todo", "unimplemented", "write", "writeln"];

/// The notes of an expression this round reads.
pub(super) fn expression_notes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, expr: &ast::Expr) -> Vec<String> {
    let mut found = Vec::new();
    match expr {
        ast::Expr::MethodCallExpr(call) => method_notes(sema, db, call, &mut found),
        ast::Expr::CallExpr(call) => transmute_note(sema, db, call, &mut found),
        _ => {}
    }
    found
}

fn library_method(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr) -> bool {
    sema.resolve_method_call(call).is_some_and(|function| is_library(db, function.module(db).krate(db)))
}

fn method_notes(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr, found: &mut Vec<String>) {
    let Some(name) = call.name_ref().map(|name| name.text().to_string()) else { return };
    let no_arguments = call.arg_list().is_some_and(|list| list.args().next().is_none());
    if !no_arguments || !library_method(sema, db, call) {
        return;
    }
    let (Some(receiver), Some(made)) = (call.receiver().and_then(|receiver| sema.type_of_expr(&receiver)), sema.type_of_expr(&ast::Expr::MethodCallExpr(call.clone()))) else { return };
    match name.as_str() {
        "cast" => expression_types::pointer_alignment(db, &receiver.original, &made.original, found),
        "to_owned" => {
            let held = receiver.original.strip_references();
            let aggregate = held.as_array(db).is_some() || !held.tuple_fields(db).is_empty();
            if aggregate && !held.contains_unknown() && !held.is_copy(db) && held == made.original {
                found.push(IMPLICIT_CLONE_AGGREGATE.to_owned());
            }
        }
        _ => {}
    }
}

/// `transmute(value)` of the standard library, between two settled types that are not the same and
/// one of which has no defined layout.
fn transmute_note(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::CallExpr, found: &mut Vec<String>) {
    let Some(ast::Expr::PathExpr(callee)) = call.expr() else { return };
    let Some(path) = callee.path() else { return };
    if path.segment().and_then(|segment| segment.name_ref()).is_none_or(|name| name.text() != "transmute") {
        return;
    }
    let Some(PathResolution::Def(ModuleDef::Function(function))) = sema.resolve_path(&path) else { return };
    let module = function.module(db).name(db);
    if !is_library(db, function.module(db).krate(db)) || module.is_none_or(|name| !matches!(name.as_str(), "mem" | "intrinsics")) {
        return;
    }
    let mut arguments = call.arg_list().into_iter().flat_map(|list| list.args());
    let (Some(argument), None) = (arguments.next(), arguments.next()) else { return };
    let (Some(from), Some(to)) = (sema.type_of_expr(&argument), sema.type_of_expr(&ast::Expr::CallExpr(call.clone()))) else { return };
    let (from, to) = (from.original, to.original);
    let settled = |ty: &hir::Type<'_>| !ty.contains_unknown() && !expression_types::names_parameter(db, ty);
    if from != to && settled(&from) && settled(&to) && (undefined_layout(db, &from) || undefined_layout(db, &to)) {
        found.push(TRANSMUTE.to_owned());
    }
}

/// The types of the standard library whose layout the documentation promises, though no `repr` says so.
const PROMISED_LAYOUT: [&str; 3] = ["Option", "Box", "PhantomData"];

/// Whether the type is a tuple, a struct or an enum that has the default representation, or an
/// array or slice of such a type: the compiler may lay out two of them differently.
fn undefined_layout(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    if let Some(element) = ty.as_array(db).map(|(element, _)| element).or_else(|| ty.as_slice()) {
        return undefined_layout(db, &element);
    }
    if !ty.tuple_fields(db).is_empty() {
        return true;
    }
    match ty.as_adt() {
        Some(adt @ hir::Adt::Struct(declared)) => !promised(db, adt) && declared.repr(db).is_none_or(|repr| !(repr.c() || repr.transparent() || repr.int.is_some() || repr.simd())),
        Some(adt @ hir::Adt::Enum(declared)) => !promised(db, adt) && declared.repr(db).is_none_or(|repr| !(repr.c() || repr.transparent() || repr.int.is_some() || repr.simd())),
        _ => false,
    }
}

fn promised(db: &RootDatabase, adt: hir::Adt) -> bool {
    is_library(db, adt.module(db).krate(db)) && PROMISED_LAYOUT.contains(&adt.name(db).as_str())
}

impl Reader<'_> {
    /// Adds `note` to the place the range `range` of the item `owner` is spelled at in the file.
    fn note_range(&mut self, owner: &SyntaxNode, range: TextRange, note: &str) {
        let in_file = self.sema.original_range_opt(owner).is_some_and(|original| original.file_id == self.file && original.range == owner.text_range());
        let Ok(span) = Span::from_byte_range(self.text, usize::from(range.start())..usize::from(range.end())) else { return };
        if in_file {
            self.facts.entry(UnitTypeFacts::key(&span)).or_default().annotations.push(note.to_owned());
        }
    }

    /// The names a format string of a macro call captures (`{name:?}`) that are local paths.
    pub(super) fn captured_paths(&mut self, call: &ast::MacroCall, node: &SyntaxNode) {
        let named = call.path().and_then(|path| path.segment()).and_then(|segment| segment.name_ref()).map(|name| name.text().to_string());
        if named.is_none_or(|name| !FORMATTING.contains(&name.as_str())) {
            return;
        }
        let Some(tree) = call.token_tree() else { return };
        let format = tree.syntax().children_with_tokens().filter_map(|element| element.into_token()).find(|token| token.kind() == SyntaxKind::STRING);
        let Some(format) = format else { return };
        let names = captured_names(format.text());
        if names.is_empty() {
            return;
        }
        let Some(scope) = self.sema.scope(call.syntax()) else { return };
        let mut locals: Vec<(String, hir::Local)> = Vec::new();
        scope.process_all_names(&mut |name, definition| {
            if let hir::ScopeDef::Local(local) = definition {
                locals.push((name.as_str().to_owned(), local));
            }
        });
        for name in names {
            let mut found = locals.iter().filter(|(local, _)| *local == name);
            let (Some((_, local)), None) = (found.next(), found.next()) else { continue };
            let ty = local.ty(self.db).strip_references();
            let path_like = ty.as_adt().is_some_and(|adt| is_library(self.db, adt.module(self.db).krate(self.db)) && matches!(adt.name(self.db).as_str(), "Path" | "PathBuf" | "OsStr" | "OsString"));
            if path_like {
                let wrappers = node.ancestors().take_while(|up| matches!(up.kind(), SyntaxKind::MACRO_CALL | SyntaxKind::MACRO_EXPR | SyntaxKind::EXPR_STMT));
                wrappers.for_each(|up| self.annotate(&up, &format!("{CAPTURED_PATH}{name}")));
            }
        }
    }

    /// `needless-pass:ref-mut` or `needless-pass:by-value` on the parameters of a function that can be
    /// changed and whose body only reads what they hold.
    pub(super) fn parameter_notes(&mut self, function: &ast::Fn, declared: hir::Function) {
        if !expression_types::changeable(function, false) || function.body().is_none() || self.is_trait_function(declared) {
            return;
        }
        let Some(list) = function.param_list() else { return };
        for (parameter, written) in declared.params_without_self(self.db).into_iter().zip(list.params()) {
            let Some(ast::Pat::IdentPat(binding)) = written.pat() else { continue };
            if binding.mut_token().is_some() || binding.ref_token().is_some() || binding.at_token().is_some() {
                continue;
            }
            let ty = parameter.ty();
            let note = match ty.as_reference() {
                Some((inner, hir::Mutability::Mut)) if !inner.contains_unknown() => PASS_BY_REF_MUT,
                None if self.worth_borrowing(ty) => PASS_BY_VALUE,
                _ => continue,
            };
            if self.only_read(function, declared, &binding) {
                self.note_range(function.syntax(), written.syntax().text_range(), note);
            }
        }
    }

    fn is_trait_function(&self, declared: hir::Function) -> bool {
        use hir::{AsAssocItem as _, AssocItemContainer};
        match declared.as_assoc_item(self.db).map(|item| item.container(self.db)) {
            Some(AssocItemContainer::Trait(_)) => true,
            Some(AssocItemContainer::Impl(block)) => block.trait_(self.db).is_some(),
            None => false,
        }
    }

    /// A type a function could take by reference: a struct, an enum or a union that is not `Copy`, and
    /// not one of the types that are passed by value on purpose.
    fn worth_borrowing(&self, ty: &hir::Type<'_>) -> bool {
        let owned = ty.as_adt().is_some_and(|adt| !(is_library(self.db, adt.module(self.db).krate(self.db)) && matches!(adt.name(self.db).as_str(), "Option" | "Result" | "Cow" | "Rc" | "Arc" | "Box" | "Pin")));
        owned && !ty.contains_unknown() && !expression_types::names_parameter(self.db, ty) && !ty.is_copy(self.db)
    }
}

/// Parameters that a function only reads.
impl Reader<'_> {
    /// Whether the body mentions the binding, only to read what it holds, and nowhere the walk does
    /// not read (a macro, a closure, a shadowing binding, a path that is not a call).
    fn only_read(&self, function: &ast::Fn, declared: hir::Function, binding: &ast::IdentPat) -> bool {
        let (Some(body), Some(name)) = (function.body(), binding.name().map(|name| name.text().to_string())) else { return false };
        if usage::captured_in_text(body.syntax(), &name) || usage::bindings(function.syntax(), &name).len() != 1 {
            return false;
        }
        if !self.only_called(function) || !self.referenced_only_by_calls(declared) {
            return false;
        }
        let mentions = usage::spelled(body.syntax(), &name);
        !mentions.is_empty()
            && mentions.iter().all(|token| {
                let Some(path) = usage::local_path(token) else { return false };
                let nested = path.syntax().ancestors().take_while(|up| up != body.syntax()).any(|up| matches!(up.kind(), SyntaxKind::CLOSURE_EXPR | SyntaxKind::FN));
                !nested && self.reads_only(&outer_place(&path))
            })
    }

    /// Whether the function is mentioned in its file only where it is called, so that no function
    /// pointer fixes its signature.
    fn only_called(&self, function: &ast::Fn) -> bool {
        let (Some(root), Some(name)) = (function.syntax().ancestors().last(), function.name()) else { return false };
        let own = Some(name.syntax().text_range());
        usage::spelled(&root, name.text()).into_iter().filter(|token| Some(token.text_range()) != own).all(|token| {
            let method = token.parent().and_then(ast::NameRef::cast).and_then(|reference| ast::MethodCallExpr::cast(reference.syntax().parent()?));
            let path = token.parent_ancestors().find_map(ast::PathExpr::cast);
            let called = path.and_then(|path| ast::CallExpr::cast(path.syntax().parent()?).filter(|call| call.expr().is_some_and(|callee| callee.syntax() == path.syntax())));
            method.is_some() || called.is_some()
        })
    }

    /// Whether every mention of the function in the other files of the project is a call, found by
    /// the analyzer's search for its uses; a function pointer taken there fixes its signature too.
    fn referenced_only_by_calls(&self, declared: hir::Function) -> bool {
        let found = Definition::Function(declared).usages(self.sema).all();
        found.iter().all(|(_, references)| references.iter().all(|reference| match &reference.name {
            FileReferenceNode::NameRef(name) => called(name),
            _ => false,
        }))
    }

    /// Whether the use of the place only reads it: a method that takes `&self`, a shared borrow, or a
    /// value of a `Copy` type, which cannot hide a mutable reference.
    fn reads_only(&self, place: &SyntaxNode) -> bool {
        let (Some(parent), Some(expr)) = (place.parent(), ast::Expr::cast(place.clone())) else { return false };
        if let Some(call) = ast::MethodCallExpr::cast(parent.clone()) {
            let receiver = call.receiver().is_some_and(|receiver| receiver.syntax() == place);
            return if receiver { self.shared_receiver(&call, &expr) } else { self.copied(&expr) };
        }
        if let Some(borrow) = ast::RefExpr::cast(parent.clone()) {
            return borrow.mut_token().is_none() && borrow.raw_token().is_none();
        }
        if let Some(operation) = ast::BinExpr::cast(parent) {
            let assigned = matches!(operation.op_kind(), Some(ast::BinaryOp::Assignment { .. })) && operation.lhs().is_some_and(|lhs| lhs.syntax() == place);
            return !assigned && self.copied(&expr);
        }
        self.copied(&expr)
    }

    /// Whether the method takes `&self`, or takes `self` of a value that is `Copy`.
    fn shared_receiver(&self, call: &ast::MethodCallExpr, receiver: &ast::Expr) -> bool {
        let access = self.sema.resolve_method_call(call).and_then(|function| function.self_param(self.db)).map(|parameter| parameter.access(self.db));
        match access {
            Some(hir::Access::Shared) => true,
            Some(hir::Access::Owned) => self.copied(receiver),
            _ => false,
        }
    }

    fn copied(&self, expr: &ast::Expr) -> bool {
        self.sema.type_of_expr(expr).is_some_and(|info| !info.original.contains_unknown() && info.original.is_copy(self.db))
    }
}

/// Whether a name is the method of a call or the callee of a call.
fn called(name: &ast::NameRef) -> bool {
    let method = name.syntax().parent().and_then(ast::MethodCallExpr::cast).is_some();
    let path = name.syntax().ancestors().find_map(ast::PathExpr::cast);
    let callee = path.and_then(|path| ast::CallExpr::cast(path.syntax().parent()?).filter(|call| call.expr().is_some_and(|callee| callee.syntax() == path.syntax())));
    method || callee.is_some()
}

/// The place a path is part of: the path itself, widened over the field accesses, dereferences,
/// parentheses and indexings that start from it.
fn outer_place(path: &ast::PathExpr) -> SyntaxNode {
    let mut place = path.syntax().clone();
    while let Some(parent) = place.parent() {
        let continues = if let Some(field) = ast::FieldExpr::cast(parent.clone()) {
            field.expr().is_some_and(|base| base.syntax() == &place)
        } else if let Some(index) = ast::IndexExpr::cast(parent.clone()) {
            index.base().is_some_and(|base| base.syntax() == &place)
        } else if let Some(prefix) = ast::PrefixExpr::cast(parent.clone()) {
            prefix.op_kind() == Some(ast::UnaryOp::Deref)
        } else {
            ast::ParenExpr::can_cast(parent.kind())
        };
        if !continues {
            break;
        }
        place = parent;
    }
    place
}

/// The names `{name}`, `{name:?}` and the like that a format string captures.
fn captured_names(literal: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = literal;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(escaped) = after.strip_prefix('{') {
            rest = escaped;
            continue;
        }
        let length = after.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(after.len());
        let name = &after[..length];
        if name.starts_with(|c: char| c.is_alphabetic() || c == '_') && after[length..].starts_with(['}', ':']) {
            found.push(name.to_owned());
        }
        rest = after;
    }
    found
}
