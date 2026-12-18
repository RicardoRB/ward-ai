//! The types and call targets read from rust-analyzer's semantic model (#1276): the type of every
//! expression, the function a call or method call resolves to, the traits a type implements, the
//! fields of the struct a pattern names. They are answered as the [`SpanFacts`] of the place that
//! Ward's own syntax tree gives the same range, and what the analyzer cannot settle (a type it
//! only partly knows, a call it cannot resolve) is left out, so the rules that read it stay silent.
use super::asm;
use super::borrows;
use super::expression_types;
mod batch14;
mod dependent;
mod expressions;

use super::imports::Imports;
use super::{uninhabited, unsafe_ops};
use ra_ap_hir::{self as hir, AsAssocItem, AssocItemContainer, HasAttrs, HasSource, HasVisibility, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::{RootDatabase, base_db::EditionedFileId, famous_defs::FamousDefs};
use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, ast, ast::HasAttrs as _};
use ra_ap_vfs::FileId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::{CallTarget, FieldRef, SpanFacts, TypeMembers, TypeRef, UnitTypeFacts};

/// How deep a macro expansion may sit inside another before the walk stops.
const EXPANSION_DEPTH: usize = 8;

/// The typed facts of the unit at `path`, whose text is `text`, by span key; none for a file that
/// the build configuration leaves out of every crate.
/// `spelled_elsewhere` tells whether a file other than this one spells a name; `minimum` is the least Rust version the package supports.
pub(super) fn answer(db: &RootDatabase, files: &BTreeMap<String, FileId>, path: &str, text: &str, spelled_elsewhere: &dyn Fn(&str) -> bool, minimum: super::gate::msrv::Minimum) -> Option<BTreeMap<String, SpanFacts>> {
    let file = files.get(path)?;
    hir::attach_db(db, || {
        let sema = Semantics::new(db);
        let editioned = sema.attach_first_edition_opt(*file)?;
        let tree = sema.parse(editioned);
        let krate = sema.scope(tree.syntax())?.module().krate(db);
        let iterator = FamousDefs(&sema, krate).core_iter_Iterator();
        let root = krate.root_file(db);
        let binary = files.iter().any(|(name, id)| *id == root && name.ends_with("main.rs"));
        let mut reader = Reader { sema: &sema, db, text, file: editioned, iterator, binary, imports: Imports::of(tree.syntax()), facts: BTreeMap::new(), owners: BTreeMap::new(), unsettled: BTreeSet::new(), tainted: BTreeSet::new(), narrow: BTreeMap::new() };
        reader.walk(tree.syntax(), 0, None);
        for (key, notes) in super::usage::read(&sema, db, text, tree.syntax(), iterator, spelled_elsewhere) {
            reader.facts.entry(key).or_default().annotations.extend(notes);
        }
        for (key, notes) in super::liveness::read(&sema, db, text, tree.syntax()) {
            reader.facts.entry(key).or_default().annotations.extend(notes);
        }
        for (key, notes) in super::gate::read(&sema, db, text, tree.syntax(), minimum) {
            reader.facts.entry(key).or_default().annotations.extend(notes);
        }
        reader.drop_fallback_units();
        reader.drop_tainted();
        reader.drop_dependent();
        Some(reader.facts)
    })
}

struct Reader<'a> {
    sema: &'a Semantics<'a, RootDatabase>,
    db: &'a RootDatabase,
    text: &'a str,
    file: EditionedFileId,
    iterator: Option<hir::Trait>,
    /// Whether the crate is a binary, whose items nothing outside it can name.
    binary: bool,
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

    /// The key of the place `node` is spelled at in the file, when no fact is held for it yet: a node
    /// of an expansion is read only where it maps back whole to this file, and an expansion may spell
    /// one place twice.
    fn free_key(&self, node: &SyntaxNode) -> Option<String> {
        let original = self.sema.original_range_opt(node).filter(|original| original.file_id == self.file)?;
        let range = original.range;
        let span = Span::from_byte_range(self.text, usize::from(range.start())..usize::from(range.end())).ok()?;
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
        let span = Span::from_byte_range(self.text, usize::from(range.start())..usize::from(range.end())).ok();
        if let Some(span) = span.filter(|_| in_file) {
            self.facts.entry(UnitTypeFacts::key(&span)).or_insert(facts);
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
        let mut facts = SpanFacts::default();
        if let Some(info) = self.sema.type_of_expr(expr) {
            facts.ty = type_ref(self.db, &info.original);
            facts.annotations = self.type_notes(&info.original);
            if is_dereference(expr) && uninhabited::is_uninhabited(self.db, &info.original) {
                facts.annotations.push(uninhabited::NOTE.to_owned());
            }
        }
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
        match expr {
            ast::Expr::CallExpr(call) => facts.call = self.called(call),
            ast::Expr::MethodCallExpr(call) => facts.call = self.sema.resolve_method_call(call).map(|function| target(self.db, function, false)),
            ast::Expr::PathExpr(path) => facts.annotations.extend(self.tuple_variant(path)),
            _ => {}
        }
        facts.annotations.extend(self.lint_notes(expr));
        if facts != SpanFacts::default() {
            self.facts.insert(key, facts);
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
        let Ok(span) = Span::from_byte_range(self.text, usize::from(range.start())..usize::from(range.end())) else { return };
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

/// The path of an item of `module`, from its crate: `regex::re::Regex`; the names of the standard
/// library are given bare, as a Rust file writes them.
fn path_of(db: &RootDatabase, module: hir::Module, name: &hir::Name) -> String {
    let krate = module.krate(db);
    let mut parts: Vec<String> = Vec::new();
    if !is_library(db, krate) {
        parts.extend(krate.display_name(db).map(|crate_name| crate_name.to_string().replace('-', "_")));
        parts.extend(module.path_to_root(db).into_iter().rev().filter_map(|step| step.name(db)).map(|step| step.as_str().to_owned()));
    }
    parts.push(name.as_str().to_owned());
    parts.join("::")
}

fn is_global_allocator(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    ty.as_adt().is_some_and(|adt| adt.name(db).as_str() == "Global" && is_library(db, adt.module(db).krate(db)))
}

fn is_library(db: &RootDatabase, krate: hir::Crate) -> bool {
    krate.display_name(db).is_some_and(|name| matches!(name.to_string().as_str(), "core" | "alloc" | "std"))
}

/// The type as Ward spells a type fact: references are `&` and `&mut`, an array `[;N]`, a slice
/// `[]`, a tuple `(,)`, the unit `()`, a raw pointer `*const` or `*mut`, each with what it holds as
/// its argument; a type of the standard library is its bare name and any other the path of its
/// crate. None for a type the analyzer knows only in part.
fn type_ref(db: &RootDatabase, ty: &hir::Type<'_>) -> Option<TypeRef> {
    if ty.contains_unknown() {
        return None;
    }
    let one = |name: &str, held: &[&hir::Type<'_>]| -> Option<TypeRef> {
        let arguments = held.iter().map(|inner| type_ref(db, inner)).collect::<Option<Vec<_>>>()?;
        Some(TypeRef { name: name.to_owned(), arguments, array_depth: 0, primitive: false })
    };
    if let Some((inner, mutability)) = ty.as_reference() {
        return one(if mutability == hir::Mutability::Mut { "&mut" } else { "&" }, &[&inner]);
    }
    if let Some((inner, mutability)) = ty.as_raw_ptr() {
        return one(if mutability == hir::Mutability::Mut { "*mut" } else { "*const" }, &[&inner]);
    }
    if let Some((element, length)) = ty.as_array(db) {
        return one(&format!("[;{length}]"), &[&element]);
    }
    if let Some(element) = ty.as_slice() {
        return one("[]", &[&element]);
    }
    if ty.is_unit() {
        return one("()", &[]);
    }
    let fields = ty.tuple_fields(db);
    if !fields.is_empty() {
        return one("(,)", &fields.iter().collect::<Vec<_>>());
    }
    if let Some(builtin) = ty.as_builtin() {
        return Some(TypeRef { name: builtin.name().as_str().to_owned(), arguments: Vec::new(), array_depth: 0, primitive: true });
    }
    if let Some(adt) = ty.as_adt() {
        // The allocator of a collection is the global one unless the code says otherwise, and is left out.
        let arguments = ty.type_arguments().filter(|argument| !is_global_allocator(db, argument)).map(|argument| type_ref(db, &argument)).collect::<Option<Vec<_>>>()?;
        return Some(TypeRef { name: path_of(db, adt.module(db), &adt.name(db)), arguments, array_depth: 0, primitive: false });
    }
    if let Some(dynamic) = ty.as_dyn_trait() {
        return one(&format!("dyn {}", dynamic.name(db).as_str()), &[]);
    }
    if let Some(parameter) = ty.as_type_param(db) {
        return one(parameter.name(db).as_str(), &[]);
    }
    one("_", &[])
}

/// The signature of `function` as it is declared, read by the arguments of a call: a path call
/// counts the `self` parameter among them and a method call does not.
fn target(db: &RootDatabase, function: hir::Function, path_call: bool) -> CallTarget {
    let params = if path_call { function.assoc_fn_params(db) } else { function.params_without_self(db) };
    let known = |ty: &hir::Type<'_>| type_ref(db, ty).unwrap_or_else(|| TypeRef { name: "_".to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false });
    let mut annotations = Vec::new();
    if function.is_async(db) {
        annotations.push("async".to_owned());
    }
    if must_use(db, function) {
        annotations.push("must_use".to_owned());
    }
    annotations.extend(expressions::generic_notes(db, &params));
    annotations.extend(expressions::trait_note(db, function));
    let declaring_type = match function.as_assoc_item(db).map(|item| item.container(db)) {
        Some(AssocItemContainer::Impl(block)) => type_ref(db, &block.self_ty(db)),
        Some(AssocItemContainer::Trait(owner)) => TypeRef::of(path_of(db, owner.module(db), &owner.name(db))).ok(),
        None => None,
    };
    CallTarget {
        declaring_type,
        name: function.name(db).as_str().to_owned(),
        parameters: params.iter().map(|param| known(param.ty())).collect(),
        return_type: type_ref(db, &function.ret_type(db)),
        is_static: !function.has_self_param(db),
        annotations,
        ..CallTarget::default()
    }
}

/// Whether a call of `function` gives a value that must be used: the function says so, or it
/// returns a type marked `#[must_use]` (`Result` is one), read from the source, the standard
/// library's included.
fn must_use(db: &RootDatabase, function: hir::Function) -> bool {
    let marked = function.source(db).is_some_and(|source| has_must_use(source.value.attrs()));
    marked || returns_must_use(db, &function.ret_type(db))
}

fn returns_must_use(db: &RootDatabase, ty: &hir::Type<'_>) -> bool {
    let Some(adt) = ty.as_adt() else { return false };
    match adt {
        hir::Adt::Struct(declared) => declared.source(db).is_some_and(|source| has_must_use(source.value.attrs())),
        hir::Adt::Enum(declared) => declared.source(db).is_some_and(|source| has_must_use(source.value.attrs())),
        hir::Adt::Union(declared) => declared.source(db).is_some_and(|source| has_must_use(source.value.attrs())),
    }
}

fn has_must_use(mut attributes: impl Iterator<Item = ast::Attr>) -> bool {
    attributes.any(|attribute| attribute.simple_name().is_some_and(|name| name == "must_use"))
}
