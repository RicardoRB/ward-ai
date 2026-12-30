//! The facts read from rust-analyzer's semantic model: an import nothing uses, a crate-private
//! item nothing uses, and a `.clone()` on a `Copy` type. Each is answered as a [`Resolved`] on the
//! span that Ward's own syntax tree gives the same place.
use super::attribute_names;
use super::copies;
use super::large::{self, LeftOut};
use super::lines::Lines;
use super::surface::Surfaces;
use super::tested::{self, Tests};
use ra_ap_hir::{self as hir, AsAssocItem, HasAttrs as _, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::{
    RootDatabase,
    defs::Definition,
    search::SearchScope,
};
use ra_ap_syntax::{AstNode, TextRange, ast, ast::HasArgList, ast::HasAttrs, ast::HasName, ast::HasVisibility};
use ra_ap_vfs::FileId;
use ra_ap_ide_db::base_db::relevant_crates;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::types::{Resolved, SpanFacts, UnitTypeFacts};

/// Works out the name tables of the crates that can hold a file of `wanted` and of all they depend
/// on (the standard library's among them), which the first question about such a file would
/// otherwise stop to do; of every crate when no files are named. Any other crate is worked out when
/// a question first reaches it.
pub(super) fn prepare(db: &RootDatabase, wanted: Option<&[FileId]>) {
    hir::attach_db(db, || {
        let mut crates = match wanted {
            None => hir::Crate::all(db),
            Some(files) => files.iter().flat_map(|file| relevant_crates(db, *file).iter().copied().map(hir::Crate::from)).collect(),
        };
        let mut seen = std::collections::HashSet::new();
        while let Some(krate) = crates.pop() {
            if seen.insert(krate) {
                crates.extend(krate.dependencies(db).into_iter().map(|dependency| dependency.krate));
                let _ = krate.root_module(db).scope(db, None);
            }
        }
        if log::log_enabled!(log::Level::Debug) {
            let mut names: Vec<String> = seen.iter().filter_map(|krate| krate.display_name(db)).map(|name| name.to_string()).collect();
            names.sort_unstable();
            log::debug!("event=rust_facts_crates_prepared count={} crates={}", names.len(), names.join(","));
        }
    });
}

/// What the questions about one file read: the database, the file of each unit, what the files
/// spell and the names each file hides, which one file's answer leaves for the next.
pub(super) struct Context<'a> {
    pub db: &'a RootDatabase,
    pub files: &'a BTreeMap<String, FileId>,
    /// The files whose source root holds only tests, benches and examples, with their root.
    pub apart: &'a BTreeMap<FileId, usize>,
    /// The root files of the tests, benches and examples.
    pub tests: &'a BTreeSet<FileId>,
    pub surfaces: &'a Surfaces,
    pub hidden: &'a Mutex<BTreeMap<String, Arc<Names>>>,
    /// The bodies the database does not hold, whose names hide uses.
    pub left_out: &'a LeftOut,
}

/// The facts of the unit at `path`, whose text is `text`, by span key; none for a file that the
/// build configuration leaves out of every crate.
pub(super) fn answer(context: &Context<'_>, path: &str, text: &str) -> Option<BTreeMap<String, SpanFacts>> {
    let file = context.files.get(path)?;
    hir::attach_db(context.db, || {
        let sema = Semantics::new(context.db);
        let tests = Tests { sema: &sema, roots: context.tests };
        let hidden = Hidden { tests, context, asking: context.apart.get(file).copied(), asked: path };
        let editioned = sema.attach_first_edition_opt(*file)?;
        let tree = sema.parse(editioned);
        if left_out(&sema, context.db, tree.syntax()) {
            return None;
        }
        let mut facts = BTreeMap::new();
        let lines = Lines::new(text);
        let mut mark = |range: TextRange, fact: Resolved| {
            let bytes = usize::from(range.start())..usize::from(range.end());
            if let Ok(span) = lines.span(bytes) {
                facts.entry(UnitTypeFacts::key(&span)).or_insert_with(SpanFacts::default).more.add_resolved(fact);
            }
        };
        for node in tree.syntax().descendants() {
            if let Some(tree) = ast::UseTree::cast(node.clone()) {
                if unused_import(&sema, context.db, &hidden, *file, &tree) {
                    mark(tree.syntax().text_range(), Resolved::UnusedImport);
                }
            } else if let Some(call) = ast::MethodCallExpr::cast(node.clone()) {
                if clone_on_copy(&sema, context.db, &call) {
                    mark(call.syntax().text_range(), Resolved::CloneOnCopy);
                }
            } else if let Some(name) = dead_item(&sema, &hidden, editioned, &node) {
                mark(name, Resolved::UnusedItem);
            }
        }
        tested::drop_left_out(&sema, tree.syntax(), &lines, &mut facts);
        Some(facts)
    })
}

/// Whether the build configuration leaves out the whole file of `tree`, by its own `#![cfg(..)]`.
/// Such a crate root is a module with nothing in it, where every import would seem unused.
pub(super) fn left_out(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, tree: &ra_ap_syntax::SyntaxNode) -> bool {
    sema.scope(tree).map(|scope| scope.module()).is_some_and(|module| module.attrs(db).cfgs(db).is_some_and(|cfg| module.krate(db).cfg(db).check(cfg) == Some(false)))
}

/// The names a file hides: those that the shipped build spells too, and those of test code alone.
#[derive(Default)]
pub(super) struct Names {
    shipped: BTreeSet<String>,
    tests: BTreeSet<String>,
    /// What the bodies that could be left out mention: they count for the other files only.
    candidates_shipped: BTreeSet<String>,
    candidates_tests: BTreeSet<String>,
}

/// The names written in attributes and in macro calls the analyzer cannot expand (a procedural
/// macro is never loaded), where a use of an item is hidden from the semantic model. Only the files
/// that spell a name are read for it, and what a file hides is worked out once.
struct Hidden<'a> {
    tests: Tests<'a>,
    context: &'a Context<'a>,
    /// The source root of the file asked about, when it holds only tests, benches and examples.
    asking: Option<usize>,
    /// The path of the file asked about.
    asked: &'a str,
}

impl<'a> Hidden<'a> {
    /// The files that spell `name` and can hold a use of an item of the file asked about. Tests,
    /// benches and examples cannot name a private item of other code, and reading them would work
    /// out their crates.
    fn spelling<'n>(&'n self, name: &'n str) -> impl Iterator<Item = &'a str> + 'n {
        self.context.surfaces.spelling(name).filter(|path| {
            let root = self.context.files.get(*path).and_then(|file| self.context.apart.get(file));
            root.is_none_or(|root| Some(*root) == self.asking)
        })
    }

    /// Whether a file hides a use of `name`; with `all`, one in test code counts.
    fn contains(&self, name: &str, all: bool) -> bool {
        self.spelling(name).any(|path| {
            let names = self.of_file(path);
            let elsewhere = path != self.asked;
            names_one(&names.shipped, name) || (all && names_one(&names.tests, name)) || (elsewhere && (names_one(&names.candidates_shipped, name) || (all && names_one(&names.candidates_tests, name))))
        })
    }

    /// Whether another file that several crates hold, `krate` among them, mentions `name`. The
    /// analyzer resolves what such a module says in one of its crates only, so by name a use there
    /// is one of the item that each of them has.
    fn shared(&self, name: &str, asked: FileId, krate: hir::Crate, all: bool) -> bool {
        let sema = self.tests.sema;
        self.spelling(name).filter_map(|path| self.context.files.get(path)).any(|&file| {
            if file == asked {
                return false;
            }
            let crates: Vec<hir::Crate> = sema.file_to_module_defs(file).map(|module| module.krate(sema.db)).collect();
            if crates.len() < 2 || !crates.contains(&krate) {
                return false;
            }
            let Some(editioned) = sema.attach_first_edition_opt(file) else { return false };
            let tree = sema.parse(editioned);
            let mut mentions = tree.syntax().descendants_with_tokens().filter_map(|element| element.into_token()).filter(|token| mentions(token, name));
            mentions.any(|token| all || token.parent().is_some_and(|holder| !self.tests.only(file, &holder)))
        })
    }

    fn of_file(&self, path: &str) -> Arc<Names> {
        if let Some(known) = self.context.hidden.lock().unwrap_or_else(PoisonError::into_inner).get(path) {
            return Arc::clone(known);
        }
        let names = Arc::new(hidden_in(&self.tests, self.context, path));
        self.context.hidden.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned(), Arc::clone(&names));
        names
    }
}

/// Whether `token` is a mention of `name`, not the place that declares it.
fn mentions(token: &ra_ap_syntax::SyntaxToken, name: &str) -> bool {
    token.text() == name && token.parent().is_some_and(|holder| ast::NameRef::can_cast(holder.kind()) || holder.kind() == ra_ap_syntax::SyntaxKind::TOKEN_TREE)
}

/// Whether `names` holds `name` itself or a part that a macro joins into it: `start*`, `*end` or
/// `*middle*`.
pub(super) fn names_one(names: &BTreeSet<String>, name: &str) -> bool {
    let joins = |part: &String| match (part.strip_prefix('*'), part.strip_suffix('*')) {
        (Some(rest), Some(_)) => name.contains(rest.trim_end_matches('*')),
        (Some(end), None) => name.ends_with(end),
        (None, Some(start)) => name.starts_with(start),
        (None, None) => false,
    };
    names.contains(name) || names.iter().any(joins)
}

/// Whether `name`, a mention in a `use` of the item that `tree` imports into `module`, is no use
/// of that import: it is in `tree`, it names the item by a path of its own (`use a::b::c;`), or it
/// ends another plain import of the module. A `use` whose path goes through the imported name
/// (`use b::c;`), re-exports it or renames it uses the import.
fn is_own_import(sema: &Semantics<'_, RootDatabase>, name: &ra_ap_syntax::SyntaxNode, module: hir::Module, tree: &ast::UseTree) -> bool {
    let Some(other) = name.ancestors().find_map(ast::UseTree::cast) else { return false };
    if sema.scope(name).is_none_or(|scope| scope.module() != module) {
        return false;
    }
    let last = other.use_tree_list().is_none() && other.path().and_then(|path| path.segment()?.name_ref()).is_some_and(|last| last.syntax() == name);
    let plain = other.rename().is_none() && other.syntax().ancestors().find_map(ast::Use::cast).is_some_and(|item| item.visibility().is_none());
    other.syntax() == tree.syntax() || !through_module(sema, name, module) || (last && plain)
}

/// Whether the path of a `use` that holds `name` reaches it as a name of `module`: `name` starts
/// the path, or what is written before it names the module.
fn through_module(sema: &Semantics<'_, RootDatabase>, name: &ra_ap_syntax::SyntaxNode, module: hir::Module) -> bool {
    let qualifier = name.parent().and_then(ast::PathSegment::cast).and_then(|segment| segment.parent_path().qualifier());
    // The path before the braces that hold the name, as in `use a::{b}`.
    let prefix = || name.ancestors().filter_map(ast::UseTreeList::cast).find_map(|list| list.syntax().parent().and_then(ast::UseTree::cast)?.path());
    qualifier.or_else(prefix).is_none_or(|before| sema.resolve_path(&before) == Some(PathResolution::Def(ModuleDef::Module(module))))
}

/// An import, other than a glob or a re-export, that nothing in its module or the modules below
/// uses, by any of the names it brings in.
fn unused_import(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, hidden: &Hidden<'_>, file: FileId, tree: &ast::UseTree) -> bool {
    if tree.use_tree_list().is_some() || tree.star_token().is_some() {
        return false;
    }
    let Some(item) = tree.syntax().ancestors().find_map(ast::Use::cast) else { return false };
    let attributes_allow = item.attrs().any(|a| a.syntax().text().to_string().contains("allow") || a.syntax().text().to_string().contains("expect"));
    if item.visibility().is_some() || attributes_allow || tree.rename().is_some_and(|r| r.underscore_token().is_some()) {
        return false;
    }
    let Some(path) = tree.path() else { return false };
    let spelled = tree.rename().and_then(|r| r.name()).map_or_else(|| path.segment().map(|s| s.syntax().text().to_string()).unwrap_or_default(), |n| n.text().to_string());
    if !is_active(sema, item.syntax()) || item.attrs().any(|a| a.syntax().text().to_string().contains("cfg")) {
        return false;
    }
    let Some(module) = sema.scope(tree.syntax()).map(|scope| scope.module()) else { return false };
    let Some(resolved) = sema.resolve_path_per_ns(&path).filter(|r| r.any().is_some()) else { return false };
    let scope = SearchScope::module_and_children(db, module);
    let definitions: Vec<Definition<'_>> = [resolved.type_ns, resolved.value_ns, resolved.macro_ns]
        .into_iter()
        .flatten()
        .filter_map(|r| match r {
            PathResolution::Def(d) => Some(Definition::from(d)),
            _ => None,
        })
        .collect();
    // A trait is used through its methods, which the macros of the standard library spell in
    // code the analyzer does not search (`write!` calls `write_fmt`): never decided from names.
    if matches!(resolved.type_ns, Some(PathResolution::Def(ModuleDef::Trait(_)))) {
        return false;
    }
    // An alias re-export (`pub use a::b as c`) is spelled with a name the search does not follow.
    let last = path.segment().and_then(|s| s.name_ref()).map(|n| n.text().to_string());
    let renamed_elsewhere = definitions.iter().any(|d| d.name(db).map(|n| n.as_str().to_owned()) != last);
    if definitions.is_empty() || renamed_elsewhere {
        return false;
    }
    let rename = tree.rename();
    let all = hidden.tests.only(file, item.syntax());
    let unused = !definitions.into_iter().any(|def| {
        let mut used = false;
        def.usages(sema).in_scope(&scope).with_rename(rename.as_ref()).search(&mut |file, reference| {
            let node = match &reference.name {
                ra_ap_ide_db::search::FileReferenceNode::Name(n) => Some(n.syntax().clone()),
                ra_ap_ide_db::search::FileReferenceNode::NameRef(n) => Some(n.syntax().clone()),
                _ => None,
            };
            let own = node.as_ref().is_some_and(|n| is_own_import(sema, n, module, tree));
            if !own && (all || !hidden.tests.reference(file, reference.range)) {
                used = true;
            }
            used
        });
        used
    });
    unused && !hidden.contains(&spelled, all) && !hidden.shared(&spelled, file, module.krate(db), all)
}

/// How deep a macro call may sit inside others before its names are no longer looked for.
const NESTED_MACROS: usize = 8;

/// The built-in attributes that leave an item as it is. Any other one can have the item used where
/// the analyzer does not see it: the compiler, a test harness or the linker calls it, a lint is set
/// for it, or it is a macro of another crate, which is never expanded here and may do anything.
const INERT: [&str; 13] = ["doc", "inline", "cold", "must_use", "derive", "repr", "deprecated", "track_caller", "non_exhaustive", "target_feature", "warn", "deny", "forbid"];

/// The tools whose attributes only speak to the tool.
const TOOLS: [&str; 3] = ["rustfmt", "clippy", "diagnostic"];

/// Whether the attribute written as `text` (`#[inline]`, `#[clippy::msrv = ".."]`) changes nothing
/// about who uses its item.
fn inert(text: &str) -> bool {
    let inside = text.split_once('[').map_or("", |(_, inside)| inside.trim_start());
    let name = inside.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).next().unwrap_or_default();
    match name.split_once("::") {
        Some((tool, _)) => TOOLS.contains(&tool),
        None => INERT.contains(&name),
    }
}

/// The name of a crate-private item that nothing but itself names.
fn dead_item(sema: &Semantics<'_, RootDatabase>, hidden: &Hidden<'_>, editioned: ra_ap_ide_db::base_db::EditionedFileId, node: &ra_ap_syntax::SyntaxNode) -> Option<TextRange> {
    let (definition, name, restricted, attributes): (Definition<'_>, ast::Name, bool, Vec<String>) = if let Some(f) = ast::Fn::cast(node.clone()) {
        let in_impl = f.syntax().parent().is_some_and(|p| matches!(p.parent().map(|g| g.kind()), Some(k) if ast::Impl::can_cast(k) || ast::Trait::can_cast(k)));
        if in_impl {
            return None;
        }
        (Definition::from(sema.to_def(&f)?), f.name()?, restricted(f.visibility()), texts(f.attrs()))
    } else if let Some(s) = ast::Struct::cast(node.clone()) {
        (Definition::Adt(hir::Adt::Struct(sema.to_def(&s)?)), s.name()?, restricted(s.visibility()), texts(s.attrs()))
    } else if let Some(e) = ast::Enum::cast(node.clone()) {
        (Definition::Adt(hir::Adt::Enum(sema.to_def(&e)?)), e.name()?, restricted(e.visibility()), texts(e.attrs()))
    } else if let Some(c) = ast::Const::cast(node.clone()) {
        let in_impl = c.syntax().parent().is_some_and(|p| matches!(p.parent().map(|g| g.kind()), Some(k) if ast::Impl::can_cast(k) || ast::Trait::can_cast(k)));
        if in_impl {
            return None;
        }
        (Definition::from(sema.to_def(&c)?), c.name()?, restricted(c.visibility()), texts(c.attrs()))
    } else {
        let s = ast::Static::cast(node.clone())?;
        (Definition::from(sema.to_def(&s)?), s.name()?, restricted(s.visibility()), texts(s.attrs()))
    };
    let spelled = name.text();
    let entry = spelled == "main" || spelled.starts_with('_');
    let kept = !attributes.iter().all(|attribute| inert(attribute));
    if entry || kept || !restricted || !is_active(sema, node) {
        return None;
    }
    let definitions = copies::of(sema, definition, editioned.file_id(sema.db), node);
    let all = hidden.tests.only(editioned.file_id(sema.db), node);
    let used = definitions.iter().any(|definition| used_elsewhere(sema, &hidden.tests, definition, editioned, node.text_range(), all));
    let krate = sema.scope(node)?.module().krate(sema.db);
    let found = used || hidden.contains(spelled, all) || hidden.shared(spelled, editioned.file_id(sema.db), krate, all) || shorthand_use(sema, hidden, &definitions, spelled, all);
    (!found).then(|| name.syntax().text_range())
}

/// Whether the analyzer finds a use of the item outside its own text; with `all`, one in test code
/// counts.
fn used_elsewhere<'db>(sema: &Semantics<'db, RootDatabase>, tests: &Tests<'_>, definition: &Definition<'db>, editioned: ra_ap_ide_db::base_db::EditionedFileId, own_range: TextRange, all: bool) -> bool {
    let mut used = false;
    definition.usages(sema).search(&mut |file, reference| {
        let outside = file != editioned || reference.range.start() < own_range.start() || reference.range.end() > own_range.end();
        used = outside && (all || !tests.reference(file, reference.range));
        used
    });
    used
}

/// Whether a struct literal anywhere names the item as a field shorthand (`Hooks { open }`). The
/// analyzer reads that name as the field only and reports no use of the function, constant or
/// static that gives the field its value, so the files that spell the name are read for it.
fn shorthand_use(sema: &Semantics<'_, RootDatabase>, hidden: &Hidden<'_>, definitions: &[Definition<'_>], name: &str, all: bool) -> bool {
    hidden.spelling(name).any(|path| {
        let Some(editioned) = hidden.context.files.get(path).and_then(|file| sema.attach_first_edition_opt(*file)) else { return false };
        let tree = sema.parse(editioned);
        tree.syntax().descendants().filter_map(ast::RecordExprField::cast).filter(|field| field.colon_token().is_none() && (all || !hidden.tests.reference(editioned, field.syntax().text_range()))).any(|field| {
            let Some(ast::Expr::PathExpr(expr)) = field.expr() else { return false };
            let Some(path) = expr.path().filter(|path| path.qualifier().is_none() && path.segment().and_then(|s| s.name_ref()).is_some_and(|n| n.text() == name)) else { return false };
            matches!(sema.resolve_path(&path), Some(PathResolution::Def(def)) if definitions.contains(&Definition::from(def)))
        })
    })
}

fn restricted(visibility: Option<ast::Visibility>) -> bool {
    visibility.is_none_or(|v| v.syntax().text().to_string().contains('('))
}

fn texts(attributes: impl Iterator<Item = ast::Attr>) -> Vec<String> {
    attributes.map(|a| a.syntax().text().to_string()).collect()
}

/// A call of `Clone::clone` whose receiver, once its references are taken off, is `Copy`.
fn clone_on_copy(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, call: &ast::MethodCallExpr) -> bool {
    if call.name_ref().is_none_or(|n| n.text() != "clone") || call.arg_list().is_some_and(|a| a.args().next().is_some()) {
        return false;
    }
    let Some(function) = sema.resolve_method_call(call) else { return false };
    let Some(item) = function.as_assoc_item(db) else { return false };
    let from_clone = item.container_or_implemented_trait(db).is_some_and(|t| t.name(db).as_str() == "Clone");
    let Some(receiver) = call.receiver() else { return false };
    from_clone && sema.type_of_expr(&receiver).is_some_and(|info| !info.original.contains_unknown() && info.original.strip_references().is_copy(db))
}

/// Whether every module, function, impl and trait around `node` is in the semantic model, which
/// the ones the build configuration leaves out are not: nothing in them has a resolved use.
fn is_active(sema: &Semantics<'_, RootDatabase>, node: &ra_ap_syntax::SyntaxNode) -> bool {
    node.ancestors().skip(1).all(|a| {
        if let Some(m) = ast::Module::cast(a.clone()) {
            sema.to_def(&m).is_some()
        } else if let Some(f) = ast::Fn::cast(a.clone()) {
            sema.to_def(&f).is_some()
        } else if let Some(i) = ast::Impl::cast(a.clone()) {
            sema.to_def(&i).is_some()
        } else if let Some(t) = ast::Trait::cast(a.clone()) {
            sema.to_def(&t).is_some()
        } else {
            true
        }
    })
}

/// What a file hides: the names inside an attribute or a macro call that cannot be expanded, every
/// name of a file that an `include!` it holds names (the analyzer reads the included file as a file
/// of its own, so the uses in it are never found as uses of the including module), and the names
/// that the code which the configuration leaves out refers to, and those of the bodies of the file
/// that the database does not hold.
fn hidden_in(tests: &Tests<'_>, context: &Context<'_>, path: &str) -> Names {
    let mut names = Names::default();
    hide_file(tests, context.files, path, &mut names, &mut BTreeSet::new());
    if let Some(bodies) = context.files.get(path).and_then(|file| context.left_out.file(*file)) {
        names.shipped.extend(bodies.shipped.iter().cloned());
        names.tests.extend(bodies.tests.iter().cloned());
    }
    hide_candidates(tests, context, path, &mut names);
    names
}

/// Adds what the bodies of the file at `path` that could be left out mention, as
/// [`large`](super::large) records it for those that are: the blanked ones mention nothing here.
fn hide_candidates(tests: &Tests<'_>, context: &Context<'_>, path: &str, names: &mut Names) {
    let (Some(&file), Some(bodies)) = (context.files.get(path), context.surfaces.heavy().get(path)) else { return };
    let Some(editioned) = tests.sema.attach_first_edition_opt(file) else { return };
    let tree = tests.sema.parse(editioned);
    for item in tree.syntax().descendants().filter(|node| bodies.starts.iter().any(|start| large::is_at(node, *start))) {
        let into = if tests.only(file, &item) { &mut names.candidates_tests } else { &mut names.candidates_shipped };
        into.extend(large::mentioned(&item));
    }
}

/// The syntax tree of the file at `path`, unless it is not a file of a crate or `visited` holds it
/// already.
fn parse_once(sema: &Semantics<'_, RootDatabase>, files: &BTreeMap<String, FileId>, path: &str, visited: &mut BTreeSet<String>) -> Option<ast::SourceFile> {
    let editioned = files.get(path).and_then(|file| sema.attach_first_edition_opt(*file))?;
    visited.insert(path.to_owned()).then(|| sema.parse(editioned))
}

/// Every name of the file at `path` when no crate holds it since the configuration leaves it out.
fn hide_shipped_file(sema: &Semantics<'_, RootDatabase>, files: &BTreeMap<String, FileId>, path: &str, names: &mut Names) {
    let Some(file) = files.get(path).filter(|file| sema.file_to_module_defs(**file).next().is_none()) else { return };
    if let Some(tests) = tested::declared_left_out(sema, files, path) {
        let into = if tests { &mut names.tests } else { &mut names.shipped };
        into.extend(references(tested::plain_tree(sema.db, *file).syntax()));
    }
}

fn hide_file(tests: &Tests<'_>, files: &BTreeMap<String, FileId>, path: &str, names: &mut Names, visited: &mut BTreeSet<String>) {
    let sema = tests.sema;
    hide_shipped_file(sema, files, path, names);
    let Some(tree) = parse_once(sema, files, path, visited) else { return };
    let Some(&file) = files.get(path) else { return };
    let cfg = sema.scope(tree.syntax()).map(|scope| scope.module().krate(sema.db).cfg(sema.db));
    for node in tree.syntax().descendants() {
        if let Some(cfg) = cfg.filter(|cfg| tested::left_out(&node, cfg)) {
            let into = if tests.only(file, &node) || tested::needs_test(&node, cfg) { &mut names.tests } else { &mut names.shipped };
            into.extend(references(&node));
        }
        let found = hidden_by(sema, &node);
        let included = ast::MacroCall::cast(node.clone()).and_then(|call| included_path(&call, path));
        if found.is_empty() && included.is_none() {
            continue;
        }
        let into = if tests.only(file, &node) { &mut names.tests } else { &mut names.shipped };
        into.extend(found);
        if let Some(included) = included {
            hide_whole_file(sema, files, &included, into, visited);
        }
    }
}

/// The names that `node` hides: those of an attribute, of a macro call that cannot be expanded or
/// that holds one that cannot, and of a macro definition, whose body is expanded where the macro is
/// called, which the analyzer may not follow into a function pointer or a path.
fn hidden_by(sema: &Semantics<'_, RootDatabase>, node: &ra_ap_syntax::SyntaxNode) -> Vec<String> {
    if ast::Attr::can_cast(node.kind()) {
        return idents(node).chain(attribute_names::of(node)).collect();
    }
    if ast::MacroRules::can_cast(node.kind()) || ast::MacroDef::can_cast(node.kind()) {
        return idents(node).chain(joined(node)).collect();
    }
    let mut found = Vec::new();
    if let Some(call) = ast::MacroCall::cast(node.clone()) {
        match sema.expand_macro_call(&call) {
            None => found.extend(idents(node).chain(attribute_names::of(node)).chain(joined(node))),
            Some(expanded) if searched(sema, &call) => hide_unexpanded(sema, &expanded.value, 1, &mut found),
            Some(_) => {}
        }
    }
    found
}

/// The names of the macro calls of an expansion that cannot be expanded in turn: in the source they
/// are only tokens of the call around them.
fn hide_unexpanded(sema: &Semantics<'_, RootDatabase>, expansion: &ra_ap_syntax::SyntaxNode, depth: usize, found: &mut Vec<String>) {
    for call in expansion.descendants().filter_map(ast::MacroCall::cast) {
        match sema.expand_macro_call(&call) {
            None => found.extend(idents(call.syntax()).chain(joined(call.syntax()))),
            Some(expanded) if depth < NESTED_MACROS && searched(sema, &call) => hide_unexpanded(sema, &expanded.value, depth + 1, found),
            Some(_) => {}
        }
    }
}

/// Whether the expansion of `call` can hold a call that cannot be expanded: the macro is the
/// project's own, which can write one, or the tokens of the call write one.
fn searched(sema: &Semantics<'_, RootDatabase>, call: &ast::MacroCall) -> bool {
    let own = |found: hir::Macro| found.module(sema.db).krate(sema.db).display_name(sema.db).is_none_or(|name| !matches!(name.to_string().as_str(), "core" | "alloc" | "std"));
    holds_call(call) || sema.resolve_macro_call(call).is_some_and(own)
}

/// The parts of names that a macro joins, as `[<ROCKET_ $route>]` writes them: `ROCKET_*` for the
/// first part of a name, `*_ID` for the last and `*_MID_*` for one between.
pub(super) fn joined(node: &ra_ap_syntax::SyntaxNode) -> Vec<String> {
    let tokens: Vec<String> = node.descendants_with_tokens().filter_map(|element| element.into_token()).filter(|token| !token.kind().is_trivia()).map(|token| token.text().to_owned()).collect();
    let opens = (0..tokens.len()).filter(|&at| tokens[at] == "[" && tokens.get(at + 1).is_some_and(|next| next == "<"));
    opens.flat_map(|at| patterns(&name_parts(&tokens[at + 2..]))).collect()
}

/// The parts of the name that `tokens` write up to the closing `>`: the text of each, or none for
/// a variable. A modifier (`:snake`) belongs to the part before it.
fn name_parts(tokens: &[String]) -> Vec<Option<&str>> {
    let mut parts = Vec::new();
    let mut tokens = tokens.iter().map(String::as_str).take_while(|token| *token != ">");
    while let Some(token) = tokens.next() {
        match token {
            "$" => {
                tokens.next();
                parts.push(None);
            }
            ":" => {
                tokens.next();
            }
            written => parts.push(Some(written.trim_matches('"'))),
        }
    }
    parts
}

fn patterns(parts: &[Option<&str>]) -> Vec<String> {
    let last = parts.len().saturating_sub(1);
    let pattern = |(at, part): (usize, Option<&str>)| {
        let part = part.filter(|part| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '_'))?;
        match (at == 0, at == last) {
            (true, true) => Some(part.to_owned()),
            (true, false) => Some(format!("{part}*")),
            (false, true) => Some(format!("*{part}")),
            (false, false) => Some(format!("*{part}*")),
        }
    };
    parts.iter().copied().enumerate().filter_map(pattern).collect()
}

/// Whether the tokens of `call` write another macro call, `name!(..)`.
fn holds_call(call: &ast::MacroCall) -> bool {
    let Some(tokens) = call.token_tree() else { return false };
    let bangs = tokens.syntax().descendants_with_tokens().filter_map(|element| element.into_token()).filter(|token| token.kind() == ra_ap_syntax::SyntaxKind::BANG);
    let after_name = |bang: &ra_ap_syntax::SyntaxToken| bang.prev_token().is_some_and(|name| name.kind() == ra_ap_syntax::SyntaxKind::IDENT);
    let before_tree = |bang: &ra_ap_syntax::SyntaxToken| {
        std::iter::successors(bang.next_sibling_or_token(), |next| next.next_sibling_or_token()).find(|next| !next.kind().is_trivia()).is_some_and(|next| next.as_node().is_some())
    };
    bangs.into_iter().any(|bang| after_name(&bang) && before_tree(&bang))
}

/// Every name of the file at `path` and of the files it includes in turn.
pub(super) fn hide_whole_file(sema: &Semantics<'_, RootDatabase>, files: &BTreeMap<String, FileId>, path: &str, names: &mut BTreeSet<String>, visited: &mut BTreeSet<String>) {
    let Some(tree) = parse_once(sema, files, path, visited) else { return };
    names.extend(idents(tree.syntax()));
    for call in tree.syntax().descendants().filter_map(ast::MacroCall::cast) {
        if let Some(included) = included_path(&call, path) {
            hide_whole_file(sema, files, &included, names, visited);
        }
    }
}

/// The identifiers that `node` spells, without those of a path from the root of the standard library
/// (`::std::rc::Rc`), which names no import or item of the project.
fn idents(node: &ra_ap_syntax::SyntaxNode) -> impl Iterator<Item = String> {
    names_of(node.descendants_with_tokens().filter_map(|e| e.into_token()))
}

/// The names of `node` other than those it gives to the items it declares and those of paths into
/// the standard library, which are no use of an item of that name.
fn references(node: &ra_ap_syntax::SyntaxNode) -> impl Iterator<Item = String> {
    let declares = |token: &ra_ap_syntax::SyntaxToken| token.parent().filter(|name| ast::Name::can_cast(name.kind())).and_then(|name| name.parent()).is_some_and(|item| ast::Item::can_cast(item.kind()));
    names_of(node.descendants_with_tokens().filter_map(|e| e.into_token()).filter(move |token| !declares(token) && !of_standard_library(token)))
}

/// Whether `token` is part of a `use` or of a path that starts at `std`, `core` or `alloc`.
fn of_standard_library(token: &ra_ap_syntax::SyntaxToken) -> bool {
    let imported = token.parent_ancestors().filter_map(ast::UseTree::cast).last().and_then(|tree| tree.path());
    let written = || token.parent_ancestors().skip_while(|around| !ast::Path::can_cast(around.kind())).take_while(|around| ast::PathSegment::can_cast(around.kind()) || ast::Path::can_cast(around.kind())).filter_map(ast::Path::cast).last();
    let first = imported.or_else(written).and_then(|path| path.first_segment()?.name_ref());
    first.is_some_and(|first| ["std", "core", "alloc"].iter().any(|library| first.text() == *library))
}

fn names_of(found: impl Iterator<Item = ra_ap_syntax::SyntaxToken>) -> impl Iterator<Item = String> {
    let tokens: Vec<_> = found.filter(|t| !t.kind().is_trivia()).collect();
    let words = paths_merged(&tokens);
    let names = (0..words.len()).filter(|&at| words[at].1 && !in_standard_path(&words, at)).map(|at| words[at].0.clone());
    names.collect::<Vec<_>>().into_iter()
}

/// The text of each token and whether it is an identifier, with the two `:` of a `::` as one.
fn paths_merged(tokens: &[ra_ap_syntax::SyntaxToken]) -> Vec<(String, bool)> {
    let mut words: Vec<(String, bool)> = Vec::new();
    for token in tokens {
        if token.text() == ":" && words.last().is_some_and(|(last, _)| last == ":") {
            words.pop();
            words.push(("::".to_owned(), false));
        } else {
            words.push((token.text().to_owned(), token.kind() == ra_ap_syntax::SyntaxKind::IDENT));
        }
    }
    words
}

/// Whether the identifier at `at` is a segment of a path written `::std::..`, `::core::..` or `::alloc::..`.
fn in_standard_path(words: &[(String, bool)], at: usize) -> bool {
    let mut first = at;
    while first >= 2 && words[first - 1].0 == "::" && words[first - 2].1 {
        first -= 2;
    }
    let rooted = first >= 1 && words[first - 1].0 == "::" && (first < 2 || !matches!(words[first - 2].0.as_str(), ">" | "crate" | "self" | "super" | "Self"));
    rooted && matches!(words[first].0.as_str(), "std" | "core" | "alloc")
}

/// The path of the file an `include!("file.rs")` in the file at `from` names, relative to it.
pub(super) fn included_path(call: &ast::MacroCall, from: &str) -> Option<String> {
    if call.path()?.segment()?.name_ref()?.text() != "include" {
        return None;
    }
    let literal = call.token_tree()?.syntax().children_with_tokens().filter_map(|e| e.into_token()).find(|t| t.kind() == ra_ap_syntax::SyntaxKind::STRING)?;
    let name = literal.text().strip_prefix('"')?.strip_suffix('"')?;
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in name.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}
