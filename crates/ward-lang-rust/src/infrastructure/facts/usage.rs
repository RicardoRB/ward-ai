//! The facts of how a value is used (#1279): a clone nothing reads again, a collection nothing
//! reads, a binding that is only ever cast, a write lock held for reading, a `cloned()` before a
//! call that needs no owned item, and a trait imported by name that only its methods use. Each is
//! decided from the syntax of one function and what the analyzer says of the types and the
//! methods it calls, and is given as a note on the place the rule reports. A value that is named
//! anywhere the walk does not read (a macro call, a closure that moves it, a path of another shape)
//! leaves the place without a note, so the rules stay silent there.
use super::constants;
use super::large::File as LeftFile;
use super::lines::Lines;
use super::writers;
use ra_ap_hir::{self as hir, AsAssocItem, AssocItemContainer, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::ast::{HasArgList, HasAttrs, HasName, HasVisibility};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, SyntaxToken, TextRange, ast};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::types::UnitTypeFacts;

/// How many levels of macro expansion are followed when the traits a body calls are collected.
const MAX_MACRO_DEPTH: usize = 8;

/// The methods that only change a collection.
pub(super) const WRITES: [&str; 17] = [
    "push", "push_back", "push_front", "insert", "extend", "clear", "sort", "sort_by", "sort_by_key", "sort_unstable", "sort_unstable_by",
    "sort_unstable_by_key", "reverse", "dedup", "truncate", "reserve", "shrink_to_fit",
];

pub(super) const REDUNDANT_CLONE: &str = "usage:redundant-clone";
pub(super) const COLLECTION_NEVER_READ: &str = "usage:collection-never-read";
pub(super) const NEEDLESS_TYPE_CAST: &str = "usage:needless-type-cast";
pub(super) const READONLY_WRITE_LOCK: &str = "usage:readonly-write-lock";
pub(super) const REDUNDANT_ITER_CLONED: &str = "usage:redundant-iter-cloned";
pub(super) const UNUSED_TRAIT_NAME: &str = "usage:unused-trait-name";

/// What the file itself does not show: whether another file spells a name, and the bodies of the file
/// that the database does not hold.
type Unseen<'a> = (&'a dyn Fn(&str) -> bool, Option<&'a LeftFile>);

/// The notes of the unit whose lines are `lines`, by the key of the span they are given at.
pub(super) fn read<'a>(sema: &'a Semantics<'a, RootDatabase>, db: &'a RootDatabase, lines: &'a Lines<'a>, root: &SyntaxNode, iterator: Option<hir::Trait>, (elsewhere, left_out): Unseen<'a>) -> BTreeMap<String, Vec<String>> {
    let mut usage = Usage { sema, db, lines, iterator, notes: BTreeMap::new(), file: root.clone(), traits_called: None, elsewhere, left_out };
    for node in root.descendants() {
        if let Some(function) = ast::Fn::cast(node.clone()) {
            usage.in_function(&function);
        } else if let Some(call) = ast::MethodCallExpr::cast(node.clone()) {
            usage.iterator_cloned(&call);
        } else if let Some(item) = ast::Use::cast(node.clone()) {
            usage.unused_trait_names(&item);
        } else if let Some(item) = ast::Const::cast(node.clone()) {
            usage.needless_cast_of_item(&node, item.name(), item.ty(), item.body(), item.visibility().is_some());
        } else if let Some(item) = ast::Static::cast(node.clone()) {
            usage.needless_cast_of_item(&node, item.name(), item.ty(), item.body(), item.visibility().is_some() || item.mut_token().is_some());
        }
    }
    usage.notes
}

struct Usage<'a> {
    sema: &'a Semantics<'a, RootDatabase>,
    db: &'a RootDatabase,
    lines: &'a Lines<'a>,
    iterator: Option<hir::Trait>,
    notes: BTreeMap<String, Vec<String>>,
    file: SyntaxNode,
    /// The traits whose methods a call of the file reaches, worked out when a trait import asks.
    traits_called: Option<Vec<hir::Trait>>,
    /// Whether a file other than this one spells a name.
    elsewhere: &'a dyn Fn(&str) -> bool,
    /// The bodies of the file that the database does not hold, where a mention is not seen.
    left_out: Option<&'a LeftFile>,
}

/// The outermost closure or `async` block without `move` around `mention` that `call` is not in: it
/// borrows what it names.
fn borrowing_past(mention: &SyntaxNode, call: &SyntaxNode) -> Option<SyntaxNode> {
    mention.ancestors().take_while(|up| !up.text_range().contains_range(call.text_range())).filter(|up| {
        ast::ClosureExpr::cast(up.clone()).is_some_and(|closure| closure.move_token().is_none())
            || ast::BlockExpr::cast(up.clone()).is_some_and(|block| block.async_token().is_some() && block.move_token().is_none())
    }).last()
}

/// The identifier tokens spelled `name` at or below `node`, in code and in macro calls alike.
pub(super) fn spelled(node: &SyntaxNode, name: &str) -> Vec<SyntaxToken> {
    node.descendants_with_tokens().filter_map(|element| element.into_token()).filter(|token| token.kind() == SyntaxKind::IDENT && token.text() == name).collect()
}

/// Whether a string literal at or below `node` captures `name` in a format argument (`"{name}"`),
/// a use of the name that no identifier token spells.
pub(super) fn captured_in_text(node: &SyntaxNode, name: &str) -> bool {
    let opens = [format!("{{{name}}}"), format!("{{{name}:"), format!("{{{name} ")];
    node.descendants_with_tokens().filter_map(|element| element.into_token()).any(|token| token.kind() == SyntaxKind::STRING && opens.iter().any(|open| token.text().contains(open.as_str())))
}

/// The names `{name}`, `{name:?}` and the like that a format string captures.
pub(super) fn captured_names(literal: &str) -> Vec<String> {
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

/// The path expression a token is the only segment of, such as the `x` of `x.len()`.
pub(super) fn local_path(token: &SyntaxToken) -> Option<ast::PathExpr> {
    let name_ref = ast::NameRef::cast(token.parent()?)?;
    let segment = ast::PathSegment::cast(name_ref.syntax().parent()?)?;
    let path = ast::Path::cast(segment.syntax().parent()?)?;
    if path.qualifier().is_some() || path.syntax().parent().is_some_and(|parent| ast::Path::can_cast(parent.kind())) {
        return None;
    }
    ast::PathExpr::cast(path.syntax().parent()?)
}

/// The method call whose receiver is exactly `path`.
pub(super) fn receiver_of(path: &ast::PathExpr) -> Option<ast::MethodCallExpr> {
    let call = ast::MethodCallExpr::cast(path.syntax().parent()?)?;
    (call.receiver()?.syntax() == path.syntax()).then_some(call)
}

pub(super) fn method_name(call: &ast::MethodCallExpr) -> String {
    call.name_ref().map(|name| name.text().to_string()).unwrap_or_default()
}

fn is_statement(node: &SyntaxNode) -> bool {
    node.parent().is_some_and(|parent| ast::ExprStmt::can_cast(parent.kind()))
}

/// `map.entry(key)` followed by a call that inserts, whose slot is then only written: left as a
/// statement, set through `*slot = ..` or `*slot += ..`, or changed by a method of `WRITES`.
fn entry_write(entry: &ast::MethodCallExpr) -> bool {
    let receiving = |call: &ast::MethodCallExpr, inner: &SyntaxNode| call.receiver().is_some_and(|receiver| receiver.syntax() == inner);
    let Some(slot) = entry.syntax().parent().and_then(ast::MethodCallExpr::cast).filter(|slot| receiving(slot, entry.syntax())) else { return false };
    if method_name(entry) != "entry" || !matches!(method_name(&slot).as_str(), "or_insert" | "or_insert_with" | "or_default" | "or_insert_with_key") {
        return false;
    }
    let Some(outer) = slot.syntax().parent() else { return false };
    if ast::ExprStmt::can_cast(outer.kind()) {
        return true;
    }
    if let Some(deref) = ast::PrefixExpr::cast(outer.clone()) {
        let assignment = deref.syntax().parent().and_then(ast::BinExpr::cast);
        let assigned = assignment.is_some_and(|operation| matches!(operation.op_kind(), Some(ast::BinaryOp::Assignment { .. })) && operation.lhs().is_some_and(|lhs| lhs.syntax() == deref.syntax()) && is_statement(operation.syntax()));
        return deref.op_kind() == Some(ast::UnaryOp::Deref) && assigned;
    }
    ast::MethodCallExpr::cast(outer).is_some_and(|write| receiving(&write, slot.syntax()) && WRITES.contains(&method_name(&write).as_str()) && is_statement(write.syntax()))
}

pub(super) fn no_arguments(call: &ast::MethodCallExpr) -> bool {
    call.arg_list().is_some_and(|arguments| arguments.args().next().is_none())
}

pub(super) fn name_of(pattern: &ast::IdentPat) -> String {
    pattern.name().map(|name| name.text().to_string()).unwrap_or_default()
}

/// The binding patterns spelled `name` in `node`.
pub(super) fn bindings(node: &SyntaxNode, name: &str) -> Vec<ast::IdentPat> {
    node.descendants().filter_map(ast::IdentPat::cast).filter(|pattern| name_of(pattern) == name).collect()
}

/// A plain binding of one name: no `ref`, no `@` part.
pub(super) fn plain(pattern: &ast::IdentPat) -> bool {
    pattern.ref_token().is_none() && pattern.at_token().is_none()
}

/// The tokens spelled `name` in `scope` that are not the name of `binding` itself.
pub(super) fn uses_of(scope: &SyntaxNode, name: &str, binding: &ast::IdentPat) -> Vec<SyntaxToken> {
    let own = binding.name().map(|n| n.syntax().text_range());
    spelled(scope, name).into_iter().filter(|token| Some(token.text_range()) != own).collect()
}

pub(super) fn is_library(db: &RootDatabase, krate: hir::Crate) -> bool {
    krate.display_name(db).is_some_and(|name| matches!(name.to_string().as_str(), "core" | "alloc" | "std"))
}

/// Whether `call` is `Clone::clone` of a value that is not a reference or `Copy`, giving a value of
/// the same type.
pub(super) fn owned_clone(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr) -> bool {
    let Some(receiver) = call.receiver().and_then(|receiver| sema.type_of_expr(&receiver)) else { return false };
    let ty = receiver.original;
    let Some(function) = sema.resolve_method_call(call) else { return false };
    let from_clone = function.as_assoc_item(db).and_then(|item| item.container_or_implemented_trait(db)).is_some_and(|owner| owner.name(db).as_str() == "Clone" && is_library(db, owner.module(db).krate(db)));
    let same = sema.type_of_expr(&ast::Expr::from(call.clone())).is_some_and(|result| result.original == ty);
    from_clone && same && !ty.contains_unknown() && !ty.is_reference() && ty.as_raw_ptr().is_none() && !ty.is_copy(db)
}

/// Whether the value of `call` is borrowed mutably right away, as `value.clone().find(..)` does:
/// moving a binding that is not `mut` in its place would not compile.
pub(super) fn used_mutably(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr) -> bool {
    let Some(parent) = call.syntax().parent() else { return false };
    if let Some(borrow) = ast::RefExpr::cast(parent.clone()) {
        return borrow.mut_token().is_some();
    }
    let outer = ast::MethodCallExpr::cast(parent);
    outer.is_some_and(|outer| outer.receiver().is_some_and(|receiver| receiver.syntax() == call.syntax()) && !takes_shared_self(sema, db, &outer))
}

fn takes_shared_self(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr) -> bool {
    let function = sema.resolve_method_call(call);
    function.and_then(|function| function.self_param(db)).is_some_and(|parameter| parameter.access(db) == hir::Access::Shared)
}

/// Whether `node` is inside code that runs more than once or later than the code around it.
pub(super) fn repeated_between(node: &SyntaxNode, limit: &SyntaxNode) -> bool {
    node.ancestors().take_while(|ancestor| ancestor != limit).any(|ancestor| {
        matches!(ancestor.kind(), SyntaxKind::LOOP_EXPR | SyntaxKind::WHILE_EXPR | SyntaxKind::FOR_EXPR | SyntaxKind::CLOSURE_EXPR | SyntaxKind::FN)
            || ast::BlockExpr::cast(ancestor).is_some_and(|block| block.async_token().is_some() || block.const_token().is_some())
    })
}

/// Whether at most one of the two nodes runs: they sit in different branches of an `if`, or in
/// different arms of a `match`, outside the guards.
fn exclusive(first: &SyntaxNode, second: &SyntaxNode) -> bool {
    let guarded = |node: &SyntaxNode| node.ancestors().any(|up| ast::MatchGuard::can_cast(up.kind()));
    let Some(common) = first.ancestors().find(|up| up.text_range().contains_range(second.text_range())) else { return false };
    if let Some(branching) = ast::IfExpr::cast(common.clone()) {
        let then = branching.then_branch().map(|branch| branch.syntax().text_range());
        let otherwise = branching.else_branch().map(|branch| branch.syntax().text_range());
        let inside = |range: Option<TextRange>, node: &SyntaxNode| range.is_some_and(|range| range.contains_range(node.text_range()));
        return (inside(then, first) && inside(otherwise, second)) || (inside(otherwise, first) && inside(then, second));
    }
    ast::MatchArmList::can_cast(common.kind()) && !guarded(first) && !guarded(second)
}

impl Usage<'_> {
    fn note(&mut self, range: TextRange, note: &str) {
        let bytes = usize::from(range.start())..usize::from(range.end());
        if let Ok(span) = self.lines.span(bytes) {
            self.notes.entry(UnitTypeFacts::key(&span)).or_default().push(note.to_owned());
        }
    }

    fn in_function(&mut self, function: &ast::Fn) {
        let Some(body) = function.body() else { return };
        let mut clones = BTreeSet::new();
        for node in body.syntax().descendants() {
            if let Some(call) = ast::MethodCallExpr::cast(node.clone()) {
                let receiver = call.receiver().and_then(|receiver| ast::PathExpr::cast(receiver.syntax().clone()));
                if method_name(&call) == "clone" && no_arguments(&call) && let Some(path) = receiver.and_then(|path| path.path()) && path.qualifier().is_none() {
                    clones.insert(path.syntax().text().to_string());
                }
            } else if let Some(statement) = ast::LetStmt::cast(node) {
                self.in_let(function, &statement);
            }
        }
        clones.iter().for_each(|name| self.redundant_clone(function, &body, name));
    }

    fn in_let(&mut self, function: &ast::Fn, statement: &ast::LetStmt) {
        let Some(ast::Pat::IdentPat(pattern)) = statement.pat() else { return };
        if !plain(&pattern) {
            return;
        }
        self.collection_never_read(function, statement, &pattern);
        self.needless_cast_of_let(function, statement, &pattern);
        self.readonly_write_lock(statement, &pattern);
    }
}

/// Clones.
impl Usage<'_> {
    // --- redundant-clone
    /// The last `x.clone()` of a local `x` whose every other mention is another `x.clone()`: after
    /// it nothing reads `x`, so it could be moved. An earlier clone in a closure or `async` block that
    /// keeps a borrow of `x` leaves the call to the flow of the function, which knows how long it lives.
    fn redundant_clone(&mut self, function: &ast::Fn, body: &ast::BlockExpr, name: &str) {
        let found = bindings(function.syntax(), name);
        let [binding] = found.as_slice() else { return };
        if !plain(binding) || captured_in_text(function.syntax(), name) {
            return;
        }
        let (scope, from) = match binding.syntax().parent() {
            Some(parent) if ast::LetStmt::can_cast(parent.kind()) => {
                let Some(block) = parent.parent() else { return };
                (block, parent.text_range().end())
            }
            Some(parent) if ast::Param::can_cast(parent.kind()) => (body.syntax().clone(), body.syntax().text_range().start()),
            _ => return,
        };
        let mut calls = Vec::new();
        for token in uses_of(function.syntax(), name, binding) {
            let Some(call) = local_path(&token).and_then(|path| receiver_of(&path)) else { return };
            if method_name(&call) != "clone" || !no_arguments(&call) || call.syntax().text_range().start() < from {
                return;
            }
            calls.push(call);
        }
        // The clones of one branch end a path when no later clone of another path follows them.
        for call in &calls {
            let followed = calls.iter().any(|other| other.syntax().text_range().start() > call.syntax().text_range().start() && !exclusive(call.syntax(), other.syntax()));
            let borrowed = calls.iter().any(|other| self.still_borrows(other.syntax(), call.syntax()));
            if !followed && !borrowed && !repeated_between(call.syntax(), &scope) && self.clones_owned_value(call) && (binding.mut_token().is_some() || !self.used_mutably(call)) {
                self.note(call.syntax().text_range(), REDUNDANT_CLONE);
            }
        }
    }

    /// Whether a closure around `mention` may still borrow the value at `call`: it does unless an
    /// earlier `let` consumed it into a number, a `bool` or a `char`, which keeps no borrow.
    fn still_borrows(&self, mention: &SyntaxNode, call: &SyntaxNode) -> bool {
        let Some(borrower) = borrowing_past(mention, call) else { return false };
        let consumed = borrower.ancestors().find_map(ast::LetStmt::cast).filter(|statement| !statement.syntax().text_range().contains_range(call.text_range()));
        !consumed.and_then(|statement| self.sema.type_of_expr(&statement.initializer()?)).is_some_and(|info| info.original.as_builtin().is_some())
    }

    /// Whether `call` is `Clone::clone` of a value that is not a reference or `Copy`, giving a
    /// value of the same type.
    fn clones_owned_value(&self, call: &ast::MethodCallExpr) -> bool {
        owned_clone(self.sema, self.db, call)
    }

    // --- redundant-iter-cloned
    /// `.cloned()` of an iterator over references to non-`Copy` items, followed by `count()` or by
    /// `map`, `for_each`, `all` or `any` with a closure that only calls `&self` methods of its item.
    fn iterator_cloned(&mut self, outer: &ast::MethodCallExpr) {
        let Some(ast::Expr::MethodCallExpr(cloned)) = outer.receiver() else { return };
        if method_name(&cloned) != "cloned" || !no_arguments(&cloned) || !self.clones_references(&cloned) {
            return;
        }
        let arguments: Vec<ast::Expr> = outer.arg_list().map(|list| list.args().collect()).unwrap_or_default();
        let fine = match (method_name(outer).as_str(), arguments.as_slice()) {
            ("count", []) => true,
            ("map" | "for_each" | "all" | "any", [ast::Expr::ClosureExpr(closure)]) => self.item_only_borrowed(closure),
            _ => false,
        };
        if fine && self.reaches_iterator(outer) {
            self.note(outer.syntax().text_range(), REDUNDANT_ITER_CLONED);
        }
    }

    fn reaches_iterator(&self, call: &ast::MethodCallExpr) -> bool {
        let owner = |call: &ast::MethodCallExpr| self.sema.resolve_method_call(call).and_then(|function| function.as_assoc_item(self.db)).and_then(|item| item.container_or_implemented_trait(self.db));
        let iterator = |call: &ast::MethodCallExpr| owner(call).is_some_and(|owner| Some(owner) == self.iterator);
        iterator(call)
    }

    /// Whether `cloned` is `Iterator::cloned` of an iterator whose items are references to values
    /// that are not `Copy`.
    fn clones_references(&self, cloned: &ast::MethodCallExpr) -> bool {
        let (Some(iterator), Some(receiver)) = (self.iterator, cloned.receiver()) else { return false };
        if !self.reaches_iterator(cloned) {
            return false;
        }
        let Some(ty) = self.sema.type_of_expr(&receiver).map(|info| info.original) else { return false };
        let item = iterator.items(self.db).into_iter().find_map(|item| match item {
            hir::AssocItem::TypeAlias(alias) if alias.name(self.db).as_str() == "Item" => Some(alias),
            _ => None,
        });
        let Some(item) = item.and_then(|alias| ty.normalize_trait_assoc_type(self.db, &[], alias)) else { return false };
        !item.contains_unknown() && item.is_reference() && !item.strip_references().is_copy(self.db) && !item.strip_references().contains_unknown()
    }
}

/// Collections and locks.
impl Usage<'_> {
    fn used_mutably(&self, call: &ast::MethodCallExpr) -> bool {
        used_mutably(self.sema, self.db, call)
    }

    // --- collection-is-never-read
    /// A collection that is only written: every mention of it is a method call that adds to it,
    /// sorts it or empties it, whose result is dropped.
    fn collection_never_read(&mut self, function: &ast::Fn, statement: &ast::LetStmt, pattern: &ast::IdentPat) {
        let name = name_of(pattern);
        let Some(init) = statement.initializer() else { return };
        if pattern.mut_token().is_none() || captured_in_text(function.syntax(), &name) || !self.is_std_collection(&init) || bindings(function.syntax(), &name).len() != 1 {
            return;
        }
        let uses = uses_of(function.syntax(), &name, pattern);
        let only_writes = uses.iter().all(|token| {
            let call = local_path(token).and_then(|path| receiver_of(&path));
            call.is_some_and(|call| (WRITES.contains(&method_name(&call).as_str()) && is_statement(call.syntax())) || entry_write(&call)) || writers::handed_to_a_writer(self.sema, self.db, token, self.left_out)
        });
        if only_writes && !uses.is_empty() && let Some(binding) = pattern.name() {
            self.note(binding.syntax().text_range(), COLLECTION_NEVER_READ);
        }
    }

    fn is_std_collection(&self, init: &ast::Expr) -> bool {
        const COLLECTIONS: [&str; 7] = ["Vec", "VecDeque", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "BinaryHeap"];
        let Some(info) = self.sema.type_of_expr(init) else { return false };
        let Some(adt) = info.original.as_adt() else { return false };
        COLLECTIONS.contains(&adt.name(self.db).as_str()) && is_library(self.db, adt.module(self.db).krate(self.db))
    }

    // --- readonly-write-lock
    /// `let guard = lock.write().unwrap();` of a standard `RwLock` whose guard only calls methods
    /// that take `&self`.
    fn readonly_write_lock(&mut self, statement: &ast::LetStmt, pattern: &ast::IdentPat) {
        let Some(ast::Expr::MethodCallExpr(unwrap)) = statement.initializer() else { return };
        let arguments = unwrap.arg_list().map_or(0, |arguments| arguments.args().count());
        let unwrapping = (method_name(&unwrap) == "unwrap" && arguments == 0) || (method_name(&unwrap) == "expect" && arguments == 1);
        let Some(ast::Expr::MethodCallExpr(write)) = unwrap.receiver() else { return };
        if !unwrapping || method_name(&write) != "write" || !no_arguments(&write) || !self.is_std_rw_lock(&write) {
            return;
        }
        let name = name_of(pattern);
        let Some(block) = statement.syntax().parent() else { return };
        if bindings(&block, &name).len() != 1 || captured_in_text(&block, &name) {
            return;
        }
        let uses = uses_of(&block, &name, pattern);
        let reads = uses.iter().all(|token| local_path(token).and_then(|path| receiver_of(&path)).is_some_and(|call| self.takes_shared_self(&call)));
        if reads && !uses.is_empty() {
            self.note(write.syntax().text_range(), READONLY_WRITE_LOCK);
        }
    }

    fn is_std_rw_lock(&self, write: &ast::MethodCallExpr) -> bool {
        let Some(function) = self.sema.resolve_method_call(write) else { return false };
        let Some(AssocItemContainer::Impl(block)) = function.as_assoc_item(self.db).map(|item| item.container(self.db)) else { return false };
        let ty = block.self_ty(self.db);
        ty.as_adt().is_some_and(|adt| adt.name(self.db).as_str() == "RwLock" && is_library(self.db, adt.module(self.db).krate(self.db)))
    }

    fn takes_shared_self(&self, call: &ast::MethodCallExpr) -> bool {
        takes_shared_self(self.sema, self.db, call)
    }
}

/// Casts.
impl Usage<'_> {
    // --- needless-type-cast
    fn needless_cast_of_let(&mut self, function: &ast::Fn, statement: &ast::LetStmt, pattern: &ast::IdentPat) {
        let Some(init) = statement.initializer() else { return };
        self.needless_cast(function.syntax(), pattern.name(), statement.ty(), Some(init), &name_of(pattern), Some(pattern));
    }

    /// A constant or a static: a local one is read through its function, a module-level one through
    /// the file when nothing outside it can name it.
    fn needless_cast_of_item(&mut self, item: &SyntaxNode, name: Option<ast::Name>, ty: Option<ast::Type>, value: Option<ast::Expr>, public: bool) {
        let Some(label) = name.as_ref().map(|name| name.text().to_string()) else { return };
        if self.left_out.is_some_and(|bodies| bodies.mentions(&label)) {
            return;
        }
        let enclosing = item.ancestors().skip(1).find_map(ast::Fn::cast);
        let scope = match enclosing {
            Some(function) => function.syntax().clone(),
            None if public || self.has_child_files() => return,
            None => self.file.clone(),
        };
        self.needless_cast(&scope, name, ty, value, &label, None);
    }

    fn has_child_files(&self) -> bool {
        self.file.descendants().filter_map(ast::Module::cast).any(|module| module.item_list().is_none())
    }

    /// A binding of a number type, set from a constant expression, whose every mention casts it to
    /// one other number type that holds its value.
    fn needless_cast(&mut self, scope: &SyntaxNode, name: Option<ast::Name>, declared: Option<ast::Type>, value: Option<ast::Expr>, label: &str, own: Option<&ast::IdentPat>) {
        let (Some(name), Some(value)) = (name, value) else { return };
        let Some(constant) = constants::evaluate(&value) else { return };
        let written = declared.map(|ty| number_type(&ty.syntax().text().to_string())).unwrap_or(constant.written);
        let Some(from) = written else { return };
        if matches!(constant.number, constants::Number::Integer(_)) == matches!(from, "f32" | "f64") {
            return;
        }
        let own_range = name.syntax().text_range();
        if captured_in_text(scope, label) {
            return;
        }
        let mut target: Option<&str> = None;
        let mut mentions = 0;
        for token in spelled(scope, label).into_iter().filter(|token| token.text_range() != own_range) {
            let Some(cast) = local_path(&token).and_then(|path| ast::CastExpr::cast(path.syntax().parent()?)) else { return };
            let to = cast.ty().and_then(|ty| number_type(&ty.syntax().text().to_string()));
            match (to, target) {
                (Some(to), None) if to != from && holds(to, &constant.number, from) => target = Some(to),
                (Some(to), Some(known)) if to == known => {}
                _ => return,
            }
            mentions += 1;
        }
        if mentions > 0 && own.is_none_or(|pattern| bindings(scope, label).len() == 1 && plain(pattern)) {
            self.note(own_range, NEEDLESS_TYPE_CAST);
        }
    }
}

/// Traits that are imported, used or called.
impl Usage<'_> {
    /// A closure of one plain parameter, with no type written, that uses it only as the receiver of
    /// methods that take `&self`.
    fn item_only_borrowed(&self, closure: &ast::ClosureExpr) -> bool {
        let Some(list) = closure.param_list() else { return false };
        let params: Vec<ast::Param> = list.params().collect();
        let [param] = params.as_slice() else { return false };
        if param.ty().is_some() {
            return false;
        }
        let Some(body) = closure.body() else { return false };
        match param.pat() {
            Some(ast::Pat::WildcardPat(_)) => true,
            Some(ast::Pat::IdentPat(pattern)) if plain(&pattern) && pattern.mut_token().is_none() => {
                let name = name_of(&pattern);
                bindings(body.syntax(), &name).is_empty()
                    && !captured_in_text(body.syntax(), &name)
                    && spelled(body.syntax(), &name).iter().all(|token| local_path(token).and_then(|path| receiver_of(&path)).is_some_and(|call| self.takes_shared_self(&call)))
            }
            _ => false,
        }
    }

    // --- unused-trait-names
    /// `use path::Trait;` of a private import whose name the file spells nowhere else, where the
    /// calls of the file reach a method of that trait.
    fn unused_trait_names(&mut self, item: &ast::Use) {
        if item.visibility().is_some() || item.attrs().next().is_some() {
            return;
        }
        let Some(root) = item.use_tree() else { return };
        let leaves: Vec<ast::UseTree> = root.syntax().descendants().filter_map(ast::UseTree::cast).filter(|tree| tree.use_tree_list().is_none() && tree.star_token().is_none()).collect();
        for tree in leaves {
            if tree.rename().is_none() && let Some(path) = tree.path() && let Some(called) = self.imported_trait(&path) && self.trait_used_only_by_methods(&path, called) {
                self.note(tree.syntax().text_range(), UNUSED_TRAIT_NAME);
            }
        }
    }

    /// The trait a path names when it names nothing else (no type, function or macro of the name).
    fn imported_trait(&self, path: &ast::Path) -> Option<hir::Trait> {
        let segment = path.segment()?;
        segment.name_ref()?;
        let resolved = self.sema.resolve_path_per_ns(path)?;
        match (resolved.type_ns, resolved.value_ns, resolved.macro_ns) {
            (Some(hir::PathResolution::Def(hir::ModuleDef::Trait(found))), None, None) => Some(found),
            _ => None,
        }
    }

    fn trait_used_only_by_methods(&mut self, path: &ast::Path, found: hir::Trait) -> bool {
        let Some(name) = path.segment().and_then(|segment| segment.name_ref()).map(|name| name.text().to_string()) else { return false };
        // A module of another file sees this file's imports through `super`, so no file may spell the name.
        if self.has_child_files() && (self.elsewhere)(&name) {
            return false;
        }
        if self.left_out.is_some_and(|bodies| bodies.mentions(&name) || bodies.comments(&name)) {
            return false;
        }
        let spelled_once = spelled(&self.file, &name).len() == 1;
        let in_comment = self.file.descendants_with_tokens().filter_map(|element| element.into_token()).any(|token| token.kind() == SyntaxKind::COMMENT && token.text().contains(name.as_str()));
        spelled_once && !in_comment && self.called_traits().contains(&found)
    }

    /// The traits whose methods a call in the file reaches, those of the macros it expands included.
    fn called_traits(&mut self) -> &Vec<hir::Trait> {
        if self.traits_called.is_none() {
            let mut found = Vec::new();
            self.collect_called(&self.file.clone(), 0, &mut found);
            self.traits_called = Some(found);
        }
        self.traits_called.get_or_insert_with(Vec::new)
    }

    fn collect_called(&self, root: &SyntaxNode, depth: usize, found: &mut Vec<hir::Trait>) {
        for node in root.descendants() {
            if let Some(call) = ast::MethodCallExpr::cast(node.clone()) {
                let owner = self.sema.resolve_method_call(&call).and_then(|function| function.as_assoc_item(self.db)).and_then(|item| item.container_or_implemented_trait(self.db));
                found.extend(owner);
            } else if let Some(call) = ast::MacroCall::cast(node) && depth < MAX_MACRO_DEPTH && let Some(expanded) = self.sema.expand_macro_call(&call) {
                self.collect_called(&expanded.value, depth + 1, found);
            }
        }
    }
}

const INTEGERS: [(&str, u32, bool); 12] = [
    ("u8", 8, false), ("u16", 16, false), ("u32", 32, false), ("u64", 64, false), ("u128", 128, false), ("usize", 16, false),
    ("i8", 8, true), ("i16", 16, true), ("i32", 32, true), ("i64", 64, true), ("i128", 128, true), ("isize", 16, true),
];

/// The integer type a written name is, as a static name; none for any other type.
pub(super) fn primitive(written: &str) -> Option<&'static str> {
    INTEGERS.iter().find(|(known, _, _)| *known == written.trim()).map(|(known, _, _)| *known)
}

/// The integer or float type a written name is, as a static name.
fn number_type(written: &str) -> Option<&'static str> {
    match written.trim() {
        "f32" => Some("f32"),
        "f64" => Some("f64"),
        other => primitive(other),
    }
}

/// Whether the number type `to` holds the number exactly: an integer within its range (the
/// pointer-sized types as the least they can be) or, for a float, up to the width of its
/// significand; a float literal that is the same value in `to` as in the type it is written in.
fn holds(to: &str, number: &constants::Number, from: &str) -> bool {
    match number {
        constants::Number::Integer(value) => integer_fits(to, *value),
        constants::Number::Float(digits) => matches!((from, to), ("f32", "f64") | ("f64", "f32")) && float_is_exact(digits),
    }
}

/// A float literal that is one value whether it is read as `f32` or as `f64`, so changing the
/// type it is written in changes nothing a cast of it would give.
fn float_is_exact(digits: &str) -> bool {
    match (digits.parse::<f32>(), digits.parse::<f64>()) {
        (Ok(narrow), Ok(wide)) => narrow.is_finite() && wide.is_finite() && f64::from(narrow) == wide,
        _ => false,
    }
}

fn integer_fits(ty: &str, value: i128) -> bool {
    match ty {
        "f32" => value.unsigned_abs() <= 1 << 24,
        "f64" => value.unsigned_abs() <= 1 << 53,
        _ => {
            let Some((_, bits, signed)) = INTEGERS.iter().find(|(known, _, _)| *known == ty) else { return false };
            if *signed {
                *bits >= u128::BITS || (-(1_i128 << (bits - 1))..(1_i128 << (bits - 1))).contains(&value)
            } else {
                value >= 0 && (*bits >= u128::BITS - 1 || value < (1_i128 << bits))
            }
        }
    }
}
