//! The types and call targets read from rust-analyzer's semantic model (#1276): the type of every
//! expression, the function a call or method call resolves to, the traits a type implements, the
//! fields of the struct a pattern names. They are answered as the [`SpanFacts`] of the place that
//! Ward's own syntax tree gives the same range, and what the analyzer cannot settle (a type it
//! only partly knows, a call it cannot resolve) is left out, so the rules that read it stay silent.
//!
//! This file walks the syntax tree and gives each node's facts (`Reader`); how a type is spelled is
//! in `typed/spelling.rs`, the signature of a called function in `typed/call_target.rs`, and the
//! notes of the other rules in the other files of `typed/` and of `facts/`.
use super::asm;
use super::borrows;
use super::expression_types;
use super::constants;
mod batch14;
mod bounds;
mod call_target;
mod dependent;
mod expressions;
mod pointers;
mod spelling;

use call_target::target;
use spelling::{is_library, path_of, type_ref};

use super::imports::Imports;
use super::large::{File as LeftFile, LeftOut};
use super::lines::Lines;
use super::{uninhabited, unsafe_ops};
use ra_ap_hir::{self as hir, HasAttrs, HasVisibility, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::{RootDatabase, base_db::EditionedFileId, famous_defs::FamousDefs};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, ast};
use ra_ap_vfs::FileId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::types::{CallTarget, FieldRef, SpanFacts, TypeMembers, TypeRef, UnitTypeFacts};

/// How deep a macro expansion may sit inside another before the walk stops.
const EXPANSION_DEPTH: usize = 8;

/// The typed facts of the unit at `path`, whose text is `text`, by span key; none for a file that
/// the build configuration leaves out of every crate.
/// `project` is the file of each unit, the root files of the libraries and the bodies the database
/// does not hold; `spelling` gives the
/// files that spell a name; `manifests` say which Rust version and edition the file's package supports.
pub(super) fn answer(db: &RootDatabase, project: (&BTreeMap<String, FileId>, &BTreeSet<FileId>, &LeftOut), path: &str, text: &str, spelling: &dyn Fn(&str) -> Vec<FileId>, manifests: &super::gate::msrv::Parsed) -> Option<BTreeMap<String, SpanFacts>> {
    let (files, libs, left_out) = project;
    let file = files.get(path)?;
    let has_as_chunks = super::gate::msrv::allows(manifests, path, super::gate::msrv::AS_CHUNKS_VERSION);
    let captures = super::gate::msrv::captures(manifests, path);
    // Before `sema`, which borrows it for as long as it lives.
    let lines = Lines::new(text);
    let spelled_elsewhere = |name: &str| spelling(name).iter().any(|other| other != file);
    hir::attach_db(db, || {
        let sema = Semantics::new(db);
        let editioned = sema.attach_first_edition_opt(*file)?;
        let tree = sema.parse(editioned);
        if super::queries::left_out(&sema, db, tree.syntax()) {
            return None;
        }
        let krate = sema.scope(tree.syntax())?.module().krate(db);
        let iterator = FamousDefs(&sema, krate).core_iter_Iterator();
        let binary = !libs.contains(&krate.root_file(db));
        let own = left_out.file(*file);
        let mut reader = Reader { sema: &sema, db, lines: &lines, file: editioned, iterator, binary, pointers: pointers::Pointers::new(spelling, left_out), left_out: own, imports: Imports::of(tree.syntax()), facts: BTreeMap::new(), owners: BTreeMap::new(), unsettled: BTreeSet::new(), tainted: BTreeSet::new(), narrow: BTreeMap::new(), captures };
        reader.walk(tree.syntax(), 0, None);
        for (key, notes) in super::usage::read(&sema, db, &lines, tree.syntax(), iterator, (&spelled_elsewhere, own)) {
            reader.facts.entry(key).or_default().annotations.extend(notes);
        }
        for (key, notes) in super::liveness::read(&sema, db, &lines, tree.syntax()) {
            reader.facts.entry(key).or_default().annotations.extend(notes);
        }
        for (key, notes) in super::gate::read(&sema, db, &lines, tree.syntax(), has_as_chunks) {
            reader.facts.entry(key).or_default().annotations.extend(notes);
        }
        reader.drop_fallback_units();
        reader.drop_tainted();
        reader.drop_dependent();
        super::tested::drop_left_out(&sema, tree.syntax(), &lines, &mut reader.facts);
        if let Some(bodies) = own {
            bodies.drop_facts(&lines, &mut reader.facts);
        }
        Some(reader.facts)
    })
}

struct Reader<'a> {
    sema: &'a Semantics<'a, RootDatabase>,
    db: &'a RootDatabase,
    lines: &'a Lines<'a>,
    file: EditionedFileId,
    iterator: Option<hir::Trait>,
    /// Whether the crate is a binary, whose items nothing outside it can name.
    binary: bool,
    pointers: pointers::Pointers<'a>,
    /// The bodies of the file that the database does not hold.
    left_out: Option<&'a LeftFile>,
    imports: Imports,
    facts: BTreeMap<String, SpanFacts>,
    /// The body each fact was read in, by where the body starts and ends.
    owners: BTreeMap<String, Body>,
    /// The bodies in which an expression has no type the analyzer can settle.
    unsettled: BTreeSet<Body>,
    /// The bodies that name a type the analyzer cannot resolve, whose other types it fills in by unifying.
    tainted: BTreeSet<Body>,
    /// The patterns that bind names of a type that does not resolve, by body: only what depends on them is dropped.
    narrow: BTreeMap<Body, Vec<SyntaxNode>>,
    /// The format macros of the file that may capture their arguments inline.
    captures: super::gate::msrv::Captures,
}

/// Where a function, constant or static starts and ends in the file.
type Body = (u32, u32);

impl Reader<'_> {
    /// Reads every node under `root`, and the expansion of every macro call it holds, whose nodes are
    /// read where the source spells them.
    fn walk(&mut self, root: &SyntaxNode, depth: usize, inherited: Option<Body>) {
        for node in root.descendants() {
            if let Some(call) = ast::MacroCall::cast(node.clone()) {
                self.macro_call(&call, &node, depth, inherited);
            } else if let Some(expr) = ast::Expr::cast(node.clone()) {
                self.expression(&expr, &node, body_of(&node).or(inherited));
            } else {
                self.other_node(&node, body_of(&node).or(inherited));
            }
            self.read_declaration(&node, depth);
        }
    }

    /// Reads the expansion of a macro call, and marks the call when its `asm!` holds a pointer in a `nomem` block.
    fn macro_call(&mut self, call: &ast::MacroCall, node: &SyntaxNode, depth: usize, inherited: Option<Body>) {
        if depth >= EXPANSION_DEPTH {
            return;
        }
        if depth == 0 {
            self.captured_paths(call, node);
        }
        if let Some(path) = super::gate::capturing_macro(self.sema, self.db, call, self.captures) {
            self.annotate(path.syntax(), super::gate::INLINE_CAPTURES);
        }
        let Some(expanded) = self.sema.expand_macro_call(call) else { return };
        if asm::nomem_with_pointer(self.sema, &expanded.value) {
            let wrappers = node.ancestors().take_while(|up| matches!(up.kind(), SyntaxKind::MACRO_CALL | SyntaxKind::MACRO_EXPR | SyntaxKind::EXPR_STMT));
            wrappers.for_each(|up| self.annotate(&up, asm::NOTE));
        }
        self.walk(&expanded.value, depth + 1, body_of(node).or(inherited));
    }

    /// Reads a node that is neither an expression nor a macro call. A function, an `impl` and the
    /// other items also give the facts of the item rules, which read no other way.
    fn other_node(&mut self, node: &SyntaxNode, body: Option<Body>) {
        if let Some(pattern) = ast::RecordPat::cast(node.clone()) {
            self.record_pattern(&pattern, node);
        } else if let Some(implementation) = ast::Impl::cast(node.clone()) {
            self.implemented_trait(&implementation);
        } else if let Some(statement) = ast::LetStmt::cast(node.clone()) {
            self.annotation(&statement);
        } else if let Some(pattern) = ast::WildcardPat::cast(node.clone()) {
            self.wildcard(&pattern, node, body);
        }
        if let Some(function) = ast::Fn::cast(node.clone()) {
            self.returned_reference(&function);
        }
        for placed in expression_types::item(self.sema, self.db, node, self.binary) {
            self.put_range(node, placed.range, placed.facts);
        }
    }

    /// What a `_` shows: a unit value it ignores and the one variant of a `match` it stands for.
    fn wildcard(&mut self, pattern: &ast::WildcardPat, node: &SyntaxNode, body: Option<Body>) {
        let found = expression_types::wildcard(self.sema, self.db, pattern);
        let ty = found.unit.then(|| TypeRef { name: "()".to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false });
        let facts = SpanFacts { ty, annotations: found.single_variant.into_iter().collect(), ..SpanFacts::default() };
        if facts == SpanFacts::default() {
            return;
        }
        let Some(key) = self.free_key(node) else { return };
        if let Some(body) = body {
            self.owners.insert(key.clone(), body);
        }
        self.facts.insert(key, facts);
    }

    fn expression(&mut self, expr: &ast::Expr, node: &SyntaxNode, body: Option<Body>) {
        let Some(key) = self.free_key(node) else { return };
        let mut facts = self.type_facts(expr);
        facts.constant = bounds::of_argument(self.sema, self.db, expr);
        facts.annotations.extend(expression_types::notes(self.sema, self.db, expr));
        facts.annotations.extend(batch14::expression_notes(self.sema, self.db, expr));
        facts.annotations.extend(borrows::notes(self.sema, expr));
        if let Some(body) = body {
            if facts.ty.is_none() {
                self.unsettled.insert(body);
            }
            self.owners.insert(key.clone(), body);
        }
        if let Some(block) = unsafe_ops::is_unsafe_block(expr) {
            facts.annotations.push(format!("{}{}", unsafe_ops::NOTE, unsafe_ops::count(self.sema, self.db, block)));
        }
        self.reached(expr, &mut facts);
        facts.annotations.extend(self.lint_notes(expr));
        if facts != SpanFacts::default() {
            self.facts.insert(key, facts);
        }
    }
}

/// Recording facts and dropping the ones that fell back.
impl Reader<'_> {
    /// The key of the place `node` is spelled at in the file, when no fact is held for it yet: a node
    /// of an expansion is read only where it maps back whole to this file, and an expansion may spell
    /// one place twice.
    fn free_key(&self, node: &SyntaxNode) -> Option<String> {
        let original = self.sema.original_range_opt(node).filter(|original| original.file_id == self.file)?;
        let range = original.range;
        let span = self.lines.span(usize::from(range.start())..usize::from(range.end())).ok()?;
        let key = UnitTypeFacts::key(&span);
        (!self.facts.contains_key(&key)).then_some(key)
    }

    fn put(&mut self, node: &SyntaxNode, facts: SpanFacts) {
        if facts == SpanFacts::default() {
            return;
        }
        if let Some(key) = self.free_key(node) {
            self.facts.insert(key, facts);
        }
    }

    /// A fact for `range` of the item `owner`, which Ward's tree spells at a range other than the
    /// node's own; none for an item an expansion spells.
    fn put_range(&mut self, owner: &SyntaxNode, range: TextRange, facts: SpanFacts) {
        let in_file = self.sema.original_range_opt(owner).is_some_and(|original| original.file_id == self.file && original.range == owner.text_range());
        let span = self.lines.span(usize::from(range.start())..usize::from(range.end())).ok();
        if let Some(span) = span.filter(|_| in_file) {
            self.facts.entry(UnitTypeFacts::key(&span)).or_insert(facts);
        }
    }

    /// The type of `expr` and what the type says; empty for an expression the analyzer cannot type.
    fn type_facts(&self, expr: &ast::Expr) -> SpanFacts {
        let mut facts = SpanFacts::default();
        if let Some(info) = self.sema.type_of_expr(expr) {
            facts.ty = type_ref(self.db, &info.original);
            facts.annotations = self.type_notes(&info.original);
            if is_dereference(expr) && uninhabited::is_uninhabited(self.db, &info.original) {
                facts.annotations.push(uninhabited::NOTE.to_owned());
            }
        }
        facts
    }

    /// The function a call reaches, or the constructor a path names.
    fn reached(&self, expr: &ast::Expr, facts: &mut SpanFacts) {
        match expr {
            ast::Expr::CallExpr(call) => facts.call = self.called(call).map(Box::new),
            ast::Expr::MethodCallExpr(call) => facts.call = self.sema.resolve_method_call(call).map(|function| target(self.db, function, false)).map(Box::new),
            ast::Expr::PathExpr(path) => facts.annotations.extend(self.tuple_variant(path)),
            _ => {}
        }
    }

    /// Where an expression the analyzer cannot type stands in a body, a type that the analyzer falls
    /// back to when a value of that body cannot be worked out is the unit: `let x = unresolved()?;`
    /// gives `x` the type `()`. No expression of such a body is given the unit as its type.
    fn drop_fallback_units(&mut self) {
        for (key, body) in &self.owners {
            if self.unsettled.contains(body) && let Some(facts) = self.facts.get_mut(key) && facts.ty.as_ref().is_some_and(|ty| ty.name == "()") {
                facts.ty = None;
            }
        }
    }
}

/// Notes on the types of paths, calls and patterns.
impl Reader<'_> {
    /// What the type says that a name cannot: a project struct or enum, and an `Iterator`.
    fn type_notes(&self, ty: &hir::Type<'_>) -> Vec<String> {
        let mut notes = Vec::new();
        match ty.as_adt() {
            Some(hir::Adt::Struct(_)) => notes.push("kind:struct".to_owned()),
            Some(hir::Adt::Enum(_)) => notes.push("kind:enum".to_owned()),
            _ => {}
        }
        let stripped = ty.strip_references();
        let nameable = stripped.as_adt().is_some() || stripped.as_dyn_trait().is_some() || stripped.as_impl_traits(self.db).is_some() || stripped.as_type_param(self.db).is_some();
        if nameable && !stripped.contains_unknown() && self.iterator.is_some_and(|iterator| stripped.impls_trait(self.db, iterator, &[])) {
            notes.push("trait:Iterator".to_owned());
        }
        notes
    }

    /// Adds `note` to the facts of the place of `node`, which an expression of the same range may hold.
    fn annotate(&mut self, node: &SyntaxNode, note: &str) {
        let Some(original) = self.sema.original_range_opt(node).filter(|original| original.file_id == self.file) else { return };
        let range = original.range;
        let Ok(span) = self.lines.span(usize::from(range.start())..usize::from(range.end())) else { return };
        self.facts.entry(UnitTypeFacts::key(&span)).or_default().annotations.push(note.to_owned());
    }

    /// `variant:tuple` for a path to a tuple variant, which names a constructor function.
    fn tuple_variant(&self, path: &ast::PathExpr) -> Option<String> {
        let resolved = self.sema.resolve_path(&path.path()?)?;
        matches!(resolved, PathResolution::Def(ModuleDef::EnumVariant(variant)) if variant.kind(self.db) == hir::StructKind::Tuple).then(|| "variant:tuple".to_owned())
    }

    /// The function a path call names. A path the analyzer cannot resolve, of a crate it has no
    /// sources for, is given as it is written once the file's imports are expanded, marked
    /// `unresolved`: the owner and the name, and nothing about the signature.
    fn called(&self, call: &ast::CallExpr) -> Option<CallTarget> {
        let ast::Expr::PathExpr(callee) = call.expr()? else { return None };
        let path = callee.path()?;
        match self.sema.resolve_path(&path) {
            Some(PathResolution::Def(ModuleDef::Function(function))) => Some(target(self.db, function, true)),
            Some(_) => None,
            None => self.written(&path),
        }
    }

    fn written(&self, path: &ast::Path) -> Option<CallTarget> {
        let name = path.segment()?.name_ref()?.text().to_string();
        let owner = self.imports.expand(&path.qualifier()?)?;
        Some(CallTarget { name, declaring_type: TypeRef::of(owner).ok(), annotations: vec!["unresolved".to_owned()], ..CallTarget::default() })
    }

    /// The trait an `impl Trait for Type` names, at the place of its path.
    fn implemented_trait(&mut self, implementation: &ast::Impl) {
        let Some(ast::Type::PathType(written)) = implementation.trait_() else { return };
        let Some(path) = written.path() else { return };
        let name = match self.sema.resolve_trait(&path) {
            Some(known) => Some(path_of(self.db, known.module(self.db), &known.name(self.db))),
            None => self.imports.expand(&path),
        };
        if let Some(ty) = name.and_then(|name| TypeRef::of(name).ok()) {
            let annotations = expression_types::missing_provided(self.sema, self.db, implementation);
            self.put(written.syntax(), SpanFacts { ty: Some(ty), annotations, ..SpanFacts::default() });
        }
    }

    /// Marks the return type of a function that returns a reference to a type with no value.
    fn returned_reference(&mut self, function: &ast::Fn) {
        if let Some(written) = uninhabited::returned_reference(self.sema, self.db, function) {
            self.put(&written, SpanFacts { annotations: vec![uninhabited::RETURN_NOTE.to_owned()], ..SpanFacts::default() });
        }
    }

    /// The type a `let` writes after its pattern.
    fn annotation(&mut self, statement: &ast::LetStmt) {
        let Some(written) = statement.ty() else { return };
        let ty = self.sema.resolve_type(&written).and_then(|ty| type_ref(self.db, &ty));
        self.put(written.syntax(), SpanFacts { ty, ..SpanFacts::default() });
    }

    /// The fields and flags of the struct that a struct pattern names.
    fn record_pattern(&mut self, pattern: &ast::RecordPat, node: &SyntaxNode) {
        let Some(path) = pattern.path() else { return };
        let Some(PathResolution::Def(ModuleDef::Adt(hir::Adt::Struct(declared)))) = self.sema.resolve_path(&path) else { return };
        if declared.kind(self.db) != hir::StructKind::Record {
            return;
        }
        let fields = declared
            .fields(self.db)
            .into_iter()
            .map(|field| FieldRef {
                name: field.name(self.db).as_str().to_owned(),
                ty: type_ref(self.db, &field.ty(self.db)),
                annotations: if matches!(field.visibility(self.db), hir::Visibility::Public) { vec!["pub".to_owned()] } else { Vec::new() },
                ..FieldRef::default()
            })
            .collect();
        let members = TypeMembers { fields, ..TypeMembers::default() };
        let notes = if declared.attrs(self.db).is_non_exhaustive() { vec!["non_exhaustive".to_owned()] } else { Vec::new() };
        let ty = type_ref(self.db, &declared.ty(self.db));
        self.put(node, SpanFacts { ty, members: Some(Arc::new(members)), annotations: notes, ..SpanFacts::default() });
    }
}

/// A `*value` expression.
fn is_dereference(expr: &ast::Expr) -> bool {
    matches!(expr, ast::Expr::PrefixExpr(prefix) if prefix.op_kind() == Some(ast::UnaryOp::Deref))
}

/// The function, constant or static around `node`, whose body is typed as one.
fn body_of(node: &SyntaxNode) -> Option<Body> {
    let owner = node.ancestors().skip(1).find(|ancestor| matches!(ancestor.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC))?;
    let range = owner.text_range();
    Some((u32::from(range.start()), u32::from(range.end())))
}
