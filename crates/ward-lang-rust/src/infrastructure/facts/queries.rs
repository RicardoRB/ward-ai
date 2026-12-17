//! The facts read from rust-analyzer's semantic model: an import nothing uses, a crate-private
//! item nothing uses, and a `.clone()` on a `Copy` type. Each is answered as a [`Resolved`] on the
//! span that Ward's own syntax tree gives the same place.
use super::workspace::Loaded;
use ra_ap_hir::{self as hir, AsAssocItem, ModuleDef, PathResolution, Semantics};
use ra_ap_ide_db::{
    RootDatabase,
    defs::Definition,
    search::SearchScope,
};
use ra_ap_syntax::{AstNode, TextRange, ast, ast::HasArgList, ast::HasAttrs, ast::HasName, ast::HasVisibility};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::{Resolved, SpanFacts, UnitTypeFacts};

/// The facts of the unit at `path`, whose text is in `texts`, by span key; none for a file that
/// the build configuration leaves out of every crate. `texts` holds every unit of the project.
pub(super) fn answer(loaded: &Loaded, texts: &BTreeMap<&str, &str>, path: &str) -> Option<BTreeMap<String, SpanFacts>> {
    let (text, file) = (texts.get(path)?, loaded.files.get(path)?);
    hir::attach_db(&loaded.db, || {
        let sema = Semantics::new(&loaded.db);
        let hidden = Hidden { sema: &sema, loaded, texts, names: OnceCell::new() };
        let editioned = sema.attach_first_edition_opt(*file)?;
        let tree = sema.parse(editioned);
        let mut facts = BTreeMap::new();
        let mut mark = |range: TextRange, fact: Resolved| {
            let bytes = usize::from(range.start())..usize::from(range.end());
            if let Ok(span) = Span::from_byte_range(text, bytes) {
                facts.entry(UnitTypeFacts::key(&span)).or_insert_with(SpanFacts::default).resolved.push(fact);
            }
        };
        for node in tree.syntax().descendants() {
            if let Some(tree) = ast::UseTree::cast(node.clone()) {
                if unused_import(&sema, &loaded.db, &hidden, &tree) {
                    mark(tree.syntax().text_range(), Resolved::UnusedImport);
                }
            } else if let Some(call) = ast::MethodCallExpr::cast(node.clone()) {
                if clone_on_copy(&sema, &loaded.db, &call) {
                    mark(call.syntax().text_range(), Resolved::CloneOnCopy);
                }
            } else if let Some(name) = dead_item(&sema, &hidden, editioned, &node) {
                mark(name, Resolved::UnusedItem);
            }
        }
        Some(facts)
    })
}

/// The names written in attributes and in macro calls the analyzer cannot expand (a procedural
/// macro is never loaded), where a use of an item is hidden from the semantic model. Finding them
/// reads every file of the project, so it is done when a file has a candidate to report, not before.
struct Hidden<'a> {
    sema: &'a Semantics<'a, RootDatabase>,
    loaded: &'a Loaded,
    texts: &'a BTreeMap<&'a str, &'a str>,
    names: OnceCell<BTreeSet<String>>,
}

impl Hidden<'_> {
    fn contains(&self, name: &str) -> bool {
        self.names.get_or_init(|| hidden_mentions(self.sema, self.loaded, self.texts)).contains(name)
    }
}

fn is_own_import(sema: &Semantics<'_, RootDatabase>, reference_node: &ra_ap_syntax::SyntaxNode, module: hir::Module) -> bool {
    let in_use = reference_node.ancestors().any(|a| ast::Use::can_cast(a.kind()));
    in_use && sema.scope(reference_node).is_some_and(|scope| scope.module() == module)
}

/// An import, other than a glob or a re-export, that nothing in its module or the modules below
/// uses, by any of the names it brings in.
fn unused_import(sema: &Semantics<'_, RootDatabase>, db: &RootDatabase, hidden: &Hidden<'_>, tree: &ast::UseTree) -> bool {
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
    let unused = !definitions.into_iter().any(|def| {
        let mut used = false;
        def.usages(sema).in_scope(&scope).with_rename(rename.as_ref()).search(&mut |_, reference| {
            let node = match &reference.name {
                ra_ap_ide_db::search::FileReferenceNode::Name(n) => Some(n.syntax().clone()),
                ra_ap_ide_db::search::FileReferenceNode::NameRef(n) => Some(n.syntax().clone()),
                _ => None,
            };
            let own = node.as_ref().is_some_and(|n| is_own_import(sema, n, module));
            if !own {
                used = true;
            }
            used
        });
        used
    });
    unused && !hidden.contains(&spelled)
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
    let kept = attributes.iter().any(|a| ["allow", "expect", "test", "no_mangle", "export_name", "used", "proc_macro", "cfg"].iter().any(|k| a.contains(k)));
    if entry || kept || !restricted || !is_active(sema, node) {
        return None;
    }
    let own_range = node.text_range();
    let mut used = false;
    definition.usages(sema).search(&mut |file, reference| {
        let own = file == editioned && reference.range.start() >= own_range.start() && reference.range.end() <= own_range.end();
        if !own {
            used = true;
        }
        used
    });
    (!used && !hidden.contains(spelled)).then(|| name.syntax().text_range())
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

fn hidden_mentions(sema: &Semantics<'_, RootDatabase>, loaded: &Loaded, texts: &BTreeMap<&str, &str>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (path, file) in &loaded.files {
        if !texts.contains_key(path.as_str()) {
            continue;
        }
        let Some(editioned) = sema.attach_first_edition_opt(*file) else { continue };
        let tree = sema.parse(editioned);
        for node in tree.syntax().descendants() {
            let hides = if ast::Attr::can_cast(node.kind()) {
                true
            } else if let Some(call) = ast::MacroCall::cast(node.clone()) {
                sema.expand_macro_call(&call).is_none()
            } else {
                false
            };
            if hides {
                names.extend(node.descendants_with_tokens().filter_map(|e| e.into_token()).filter(|t| t.kind() == ra_ap_syntax::SyntaxKind::IDENT).map(|t| t.text().to_owned()));
            }
        }
    }
    names
}
