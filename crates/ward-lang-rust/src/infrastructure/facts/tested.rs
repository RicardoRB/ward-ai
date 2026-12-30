//! Which code the shipped build does not see, and which only it sees (#1359). The crates of the
//! project are loaded with `test` in their configuration, so a use in a test counts for the
//! analyzer. An item that the shipped build compiles is still unused when only tests use it, and a
//! name that only code under `not(test)` spells is used although that code is not loaded.
use super::lines::Lines;
use ra_ap_hir::{CfgAtom, CfgExpr, CfgOptions, HasAttrs as _, Semantics};
use ra_ap_ide_db::RootDatabase;
use ra_ap_syntax::{AstNode, SyntaxNode, TextRange, ast, ast::HasAttrs as _, ast::HasName};
use ra_ap_vfs::FileId;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::types::{SpanFacts, UnitTypeFacts};

/// The question for the files of one project, whose `roots` are the root files of its tests,
/// benches and examples.
pub(super) struct Tests<'a> {
    pub sema: &'a Semantics<'a, RootDatabase>,
    pub roots: &'a BTreeSet<FileId>,
}

impl Tests<'_> {
    /// Whether `node` of `file` is only built for tests: every crate that holds the file is a
    /// test, bench or example, or an item, statement or module around the node is left out without
    /// `test` or is a test function.
    pub(super) fn only(&self, file: FileId, node: &SyntaxNode) -> bool {
        let db = self.sema.db;
        let mut modules = self.sema.file_to_module_defs(file).peekable();
        if modules.peek().is_some() && modules.all(|module| self.roots.contains(&module.krate(db).root_file(db))) {
            return true;
        }
        let Some(module) = self.sema.scope(node).map(|scope| scope.module()) else { return false };
        let krate = module.krate(db);
        let cfg = krate.cfg(db);
        let needs_test = |condition: &CfgExpr| holds(condition, cfg, false) == Some(false) && holds(condition, cfg, true) != Some(false);
        node.ancestors().any(|around| is_test_function(&around) || conditions(&around, cfg).iter().any(needs_test))
            || std::iter::successors(Some(module), |module| module.parent(db)).any(|module| module.attrs(db).cfgs(db).is_some_and(needs_test))
    }

    /// Whether the reference at `range` of `file` is in code that only tests build.
    pub(super) fn reference(&self, file: ra_ap_ide_db::base_db::EditionedFileId, range: TextRange) -> bool {
        let tree = self.sema.parse(file);
        let found = tree.syntax().covering_element(range);
        let node = found.as_node().cloned().or_else(|| found.parent());
        node.is_some_and(|node| self.only(file.file_id(self.sema.db), &node))
    }
}

/// Whether the configuration leaves `node` out of the crate of `cfg`, which has `test`: another
/// build, without it or with another feature or platform, can read the node.
pub(super) fn left_out(node: &SyntaxNode, cfg: &CfgOptions) -> bool {
    conditions(node, cfg).iter().any(|condition| holds(condition, cfg, true) == Some(false))
}

/// Whether `node` or an item around it is only built with `test`, whatever else its condition says.
pub(super) fn needs_test(node: &SyntaxNode, cfg: &CfgOptions) -> bool {
    node.ancestors().any(|around| conditions(&around, cfg).iter().any(requires_test))
}

fn requires_test(condition: &CfgExpr) -> bool {
    match condition {
        CfgExpr::Atom(CfgAtom::Flag(name)) => name.as_str() == "test",
        CfgExpr::All(all) => all.iter().any(requires_test),
        CfgExpr::Any(any) => !any.is_empty() && any.iter().all(requires_test),
        CfgExpr::Invalid | CfgExpr::Atom(_) | CfgExpr::Not(_) => false,
    }
}

/// Whether the file at `path`, which no crate holds, is a module that the configuration leaves out:
/// a `mod` of a file beside or above it declares it under such a condition, or its own `#![cfg]`
/// does not hold. Gives whether only a build with `test` reads it.
pub(super) fn declared_left_out(sema: &Semantics<'_, RootDatabase>, files: &BTreeMap<String, FileId>, path: &str) -> Option<bool> {
    let stem = path.strip_suffix(".rs")?;
    let stem = stem.strip_suffix("/mod").unwrap_or(stem);
    let (folder, name) = stem.rsplit_once('/').unwrap_or(("", stem));
    let beside = ["mod.rs", "lib.rs", "main.rs"].map(|file| if folder.is_empty() { file.to_owned() } else { format!("{folder}/{file}") });
    beside.into_iter().chain([format!("{folder}.rs")]).filter(|parent| parent != path).find_map(|parent| {
        let file = *files.get(&parent)?;
        let Some(editioned) = sema.attach_first_edition_opt(file) else {
            return declares(&plain_tree(sema.db, file), name).then(|| declared_left_out(sema, files, &parent))?;
        };
        let tree = sema.parse(editioned);
        let cfg = sema.scope(tree.syntax())?.module().krate(sema.db).cfg(sema.db);
        let own = plain_tree(sema.db, *files.get(path)?);
        let mut declarations = tree.syntax().descendants().filter_map(ast::Module::cast).filter(|module| module.item_list().is_none() && module.name().is_some_and(|own| own.text() == name));
        declarations.find_map(|module| {
            let around = module.syntax();
            let left = around.ancestors().any(|around| left_out(&around, cfg)) || left_out(own.syntax(), cfg);
            left.then(|| needs_test(around, cfg) || needs_test(own.syntax(), cfg))
        })
    })
}

/// The syntax of a file that no crate holds.
pub(super) fn plain_tree(db: &RootDatabase, file: FileId) -> ast::SourceFile {
    use ra_ap_ide_db::base_db::SourceDatabase as _;
    ast::SourceFile::parse(db.file_text(file).text(db), ra_ap_syntax::Edition::CURRENT).tree()
}

fn declares(tree: &ast::SourceFile, name: &str) -> bool {
    tree.syntax().descendants().filter_map(ast::Module::cast).any(|module| module.name().is_some_and(|own| own.text() == name))
}

/// The conditions under which `node` is built: its `cfg` attributes, and those a `cfg_attr` adds.
fn conditions(node: &SyntaxNode, cfg: &CfgOptions) -> Vec<CfgExpr> {
    let Some(item) = ast::AnyHasAttrs::cast(node.clone()) else { return Vec::new() };
    let mut found = Vec::new();
    for meta in item.attrs().filter_map(|attribute| attribute.meta()) {
        match meta {
            ast::Meta::CfgMeta(meta) => found.extend(meta.cfg_predicate().map(CfgExpr::parse_from_ast)),
            ast::Meta::CfgAttrMeta(meta) if meta.cfg_predicate().map(CfgExpr::parse_from_ast).is_some_and(|when| holds(&when, cfg, true) == Some(true)) => {
                found.extend(meta.metas().filter_map(|inner| match inner {
                    ast::Meta::CfgMeta(inner) => inner.cfg_predicate().map(CfgExpr::parse_from_ast),
                    _ => None,
                }));
            }
            _ => {}
        }
    }
    found
}

/// Whether `condition` holds in `cfg` with `test` set to `test`.
fn holds(condition: &CfgExpr, cfg: &CfgOptions, test: bool) -> Option<bool> {
    match condition {
        CfgExpr::Invalid => None,
        CfgExpr::Atom(CfgAtom::Flag(name)) if name.as_str() == "test" => Some(test),
        CfgExpr::Atom(atom) => Some(cfg.check_atom(atom)),
        CfgExpr::Not(inner) => holds(inner, cfg, test).map(|held| !held),
        CfgExpr::All(all) => all.iter().try_fold(true, |held, inner| Some(held & holds(inner, cfg, test)?)),
        CfgExpr::Any(any) => any.iter().try_fold(false, |held, inner| Some(held | holds(inner, cfg, test)?)),
    }
}

/// Whether `node` is a function with `#[test]`, `#[bench]` or an attribute macro of that name.
fn is_test_function(node: &SyntaxNode) -> bool {
    let named = |attribute: ast::Attr| attribute.path().and_then(|path| path.segment()?.name_ref()).is_some_and(|name| name.text() == "test" || name.text() == "bench");
    ast::Fn::cast(node.clone()).is_some_and(|function| function.attrs().any(named))
}

/// Removes the facts of the code of `tree` that the configuration leaves out. The analyzer finds
/// a definition by its name, so code left out that has the name of code that is built is read as
/// that code: the attributes themselves say what is left out.
pub(super) fn drop_left_out(sema: &Semantics<'_, RootDatabase>, tree: &SyntaxNode, lines: &Lines<'_>, facts: &mut BTreeMap<String, SpanFacts>) {
    let Some(cfg) = sema.scope(tree).map(|scope| scope.module().krate(sema.db).cfg(sema.db)) else { return };
    let left_out = |node: &SyntaxNode| conditions(node, cfg).iter().any(|condition| holds(condition, cfg, true) == Some(false));
    let ranges = tree.descendants().filter(left_out).map(|node| usize::from(node.text_range().start())..usize::from(node.text_range().end()));
    let spans: Vec<_> = ranges.filter_map(|range| lines.span(range).ok()).map(|span| UnitTypeFacts::key(&span)).filter_map(|key| ends(&key)).collect();
    facts.retain(|key, _| !ends(key).is_some_and(|(start, end)| spans.iter().any(|(first, last)| *first <= start && end <= *last)));
}

/// The first and the last position of a span key, `line:column-line:column`.
pub(super) fn ends(key: &str) -> Option<((usize, usize), (usize, usize))> {
    let position = |written: &str| {
        let (line, column) = written.split_once(':')?;
        Some((line.parse().ok()?, column.parse().ok()?))
    };
    let (start, end) = key.split_once('-')?;
    Some((position(start)?, position(end)?))
}
