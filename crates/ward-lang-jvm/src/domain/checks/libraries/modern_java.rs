//! Java checks on newer language and library features (#1233): the JSpecify `@NullMarked` scope of
//! a project, Markdown documentation comments, and the unnamed variable `_`.
use crate::domain::checks::javadoc::comment_tags::is_javadoc;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, ScopeKind};
use crate::domain::checks::library_names::from_packages;
use ward_analysis_engine::domain::check::{ProjectCheck, RuleCheck, UnitViews, text};
use ward_analysis_engine::domain::rule::{ProjectMatch, RuleMatch};

const PACKAGE_INFO: &str = "package-info.java";
const MODULE_INFO: &str = "module-info.java";
const JSPECIFY: &str = "org.jspecify.annotations";

/// Where a `@NullMarked` annotation is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullMarkedSite {
    /// On each top-level type of a package that has no marked `package-info.java`.
    Class,
    /// On the package declaration of each `package-info.java`.
    PackageInfo,
}

/// Reports the places that lack `@NullMarked` in a project that uses the JSpecify annotations,
/// outside the source roots of a `@NullMarked` module: a
/// project that never imports them has not chosen to mark its code, so it gets no report.
pub struct NullMarkedCheck {
    site: NullMarkedSite,
    message: String,
}

impl NullMarkedCheck {
    /// The check of `site`, reporting with `message`.
    #[must_use]
    pub const fn new(site: NullMarkedSite, message: String) -> Self {
        Self { site, message }
    }
}

fn is_package_info(path: &str) -> bool {
    path == PACKAGE_INFO || path.ends_with(&format!("/{PACKAGE_INFO}"))
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn uses_jspecify(trees: &BTreeMap<String, SyntaxNode>) -> bool {
    trees.values().any(|tree| kids(tree, "importDeclaration").iter().any(|import| text(import).contains(JSPECIFY)))
}

/// Whether one of `annotations` is `@NullMarked`, written plain or with its package.
fn has_null_marked<'a>(annotations: impl IntoIterator<Item = &'a SyntaxNode>) -> bool {
    annotations.into_iter().any(|annotation| {
        let written: String = text(annotation).split_whitespace().collect();
        written == "@NullMarked" || written.starts_with("@NullMarked(") || written.starts_with(&format!("@{JSPECIFY}.NullMarked"))
    })
}

fn package_is_marked(tree: &SyntaxNode) -> bool {
    kid(tree, "packageDeclaration").is_some_and(|declaration| has_null_marked(kids(declaration, "annotation")))
}

fn is_module_info(path: &str) -> bool {
    path == MODULE_INFO || path.ends_with(&format!("/{MODULE_INFO}"))
}

/// The source root of each module, the folder of its `module-info.java`, and whether the module is
/// `@NullMarked`, which marks every package below it.
fn module_roots(trees: &BTreeMap<String, SyntaxNode>) -> Vec<(&str, bool)> {
    trees.iter().filter(|(path, _)| is_module_info(path)).map(|(path, tree)| (folder(path), module_is_marked(tree))).collect()
}

fn module_is_marked(tree: &SyntaxNode) -> bool {
    all_descendants(tree).into_iter().filter(|node| node.kind == "annotation").any(|node| {
        let written = text(node);
        has_null_marked([node]) && from_packages(tree, &written, &[JSPECIFY])
    })
}

/// The packages that opt out of a marked module with `@NullUnmarked`, by folder.
fn unmarked_folders(trees: &BTreeMap<String, SyntaxNode>) -> Vec<&str> {
    trees
        .iter()
        .filter(|(path, tree)| {
            is_package_info(path)
                && all_descendants(tree).into_iter().any(|node| node.kind == "annotation" && text(node).ends_with("NullUnmarked"))
        })
        .map(|(path, _)| folder(path))
        .collect()
}

/// Whether the nearest module that holds the file is marked and its package does not opt out.
fn marked_by_module(path: &str, modules: &[(&str, bool)], opted_out: &[&str]) -> bool {
    let nearest = modules.iter().filter(|(root, _)| is_below(path, root)).max_by_key(|(root, _)| root.len());
    nearest.is_some_and(|(_, marked)| *marked) && !opted_out.contains(&folder(path))
}

fn is_below(path: &str, root: &str) -> bool {
    root.is_empty() || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

fn unmarked_package_infos(trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
    let mut found = Vec::new();
    let (roots, opted_out) = (module_roots(trees), unmarked_folders(trees));
    for (path, tree) in trees.iter().filter(|(path, _)| is_package_info(path) && !marked_by_module(path, &roots, &opted_out)) {
        if !package_is_marked(tree) {
            let span = kid(tree, "packageDeclaration").map_or(tree.span, |declaration| declaration.span);
            found.push(ProjectMatch { path: path.clone(), span: Some(span), message: String::new() });
        }
    }
    found
}

fn unmarked_classes(trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
    let marked_folders: Vec<&str> = trees.iter().filter(|(path, tree)| is_package_info(path) && package_is_marked(tree)).map(|(path, _)| folder(path)).collect();
    let mut found = Vec::new();
    let (roots, opted_out) = (module_roots(trees), unmarked_folders(trees));
    for (path, tree) in trees.iter().filter(|(path, _)| !is_package_info(path) && !is_module_info(path) && !marked_by_module(path, &roots, &opted_out)) {
        if marked_folders.contains(&folder(path)) {
            continue;
        }
        for declaration in kids(tree, "typeDeclaration") {
            let marked = has_null_marked(kids(declaration, "classOrInterfaceModifier").into_iter().flat_map(|modifier| kids(modifier, "annotation")));
            if !marked {
                found.push(ProjectMatch { path: path.clone(), span: Some(declaration.span), message: String::new() });
            }
        }
    }
    found
}

impl ProjectCheck for NullMarkedCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        if !uses_jspecify(trees) {
            return Vec::new();
        }
        let found = match self.site {
            NullMarkedSite::Class => unmarked_classes(trees),
            NullMarkedSite::PackageInfo => unmarked_package_infos(trees),
        };
        found.into_iter().map(|item| ProjectMatch { message: self.message.clone(), ..item }).collect()
    }
}

/// Each Javadoc comment written with `/** ... */`, which a Markdown comment of `///` lines replaces.
pub fn traditional_javadoc() -> FindBoxed {
    Box::new(|root, _| all_descendants(root).into_iter().filter(|node| is_javadoc(node)).map(|node| Hit::at(node.span)).collect())
}

/// A lambda or catch parameter, or a local variable, that nothing mentions after its declaration,
/// which the unnamed variable `_` can stand for.
pub struct UnnamedVariableCheck {
    message: String,
}

impl UnnamedVariableCheck {
    /// The check; `{value}` in `message` is the name.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn can_be_unnamed(scope: ScopeKind, binding: BindingKind) -> bool {
    match binding {
        BindingKind::Parameter => matches!(scope, ScopeKind::Lambda | ScopeKind::Block),
        BindingKind::Variable | BindingKind::Constant => matches!(scope, ScopeKind::Function | ScopeKind::Block | ScopeKind::Lambda),
        _ => false,
    }
}

impl RuleCheck for UnnamedVariableCheck {
    /// Finds nothing: the check reads the scopes of the unit.
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_viewed(&self, _root: &SyntaxNode, _unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        let Some(view) = views.scopes.as_ref() else { return Vec::new() };
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = scopes
            .scopes()
            .iter()
            .filter(|scope| !scope.open)
            .flat_map(|scope| scope.bindings.iter().filter(move |binding| can_be_unnamed(scope.kind, binding.kind)))
            // The scopes record the initialising write at the declaration itself, which is no mention.
            .filter(|binding| !binding.name.starts_with('_') && scopes.uses_of(binding).iter().all(|used| used.span == binding.declaration))
            .map(|binding| RuleMatch::at(binding.declaration, self.message.replace("{value}", &binding.name)))
            .collect();
        found.sort_by_key(|found| found.span.map_or(0, |span| span.start_offset()));
        found
    }
}
