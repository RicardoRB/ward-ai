//! Unsafe Flask settings, read on an object that is a Flask application or its configuration, also
//! when another file of the project supplies the object.
use super::django_settings::shapes;
use super::helpers::of_kinds;
use super::resolution::{Declared, annotation_name, has_parameter, imports_package, parameter_in};
use crate::domain::flow::{module_name, top_level_class_bases};
use crate::domain::summary::origins::Origins;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{ProjectCheck, Shape, Visit, leaves, text};
use ward_analysis_engine::domain::rule::ProjectMatch;

const RECEIVER: &str = "NAME (trailer '.' !#config|secret_key)*";

static UNSAFE: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    shapes(&[
        &format!(
            r#"(expr_stmt (atom_expr {RECEIVER} (trailer '.' #config) (trailer '[' STRING/^["'](?:SESSION_COOKIE_SECURE|SESSION_COOKIE_HTTPONLY|REMEMBER_COOKIE_SECURE|REMEMBER_COOKIE_HTTPONLY)["']$/ ']')) '=' 'False')"#
        ),
        &format!(r#"(expr_stmt (atom_expr {RECEIVER} (trailer '.' #secret_key)) '=' STRING/^["'][^"']+["']$/)"#),
        &format!(
            r#"(expr_stmt (atom_expr {RECEIVER} (trailer '.' #config) (trailer '[' STRING/^["']SECRET_KEY["']$/ ']')) '=' STRING/^["'][^"']+["']$/)"#
        ),
        &format!(
            r"(expr_stmt (atom_expr {RECEIVER} (trailer '.' #config) (trailer '.' #update) (trailer '(' (^ (argument NAME/^(?:SESSION|REMEMBER)_COOKIE_(?:SECURE|HTTPONLY)$/ '=' 'False')) ..)))"
        ),
    ])
});

const FLASK: &str = "flask";
/// How many files an object is followed through, one import after another.
const DEPTH: usize = 16;
/// The words that start the setting on a receiver.
const SETTINGS: [&str; 2] = ["config", "secret_key"];

/// Whether the module a name stands for is Flask.
fn is_flask(module: Option<String>) -> bool {
    module.is_some_and(|module| module == FLASK)
}

/// The top-level module of a dotted name.
fn top(dotted: &str) -> &str {
    dotted.split('.').next().unwrap_or_default()
}

/// A file of the project with what an import or a call in it supplies.
struct File<'t> {
    path: &'t str,
    tree: &'t SyntaxNode,
    origins: OnceCell<Origins>,
    imports_flask: OnceCell<bool>,
}

impl<'t> File<'t> {
    fn new(path: &'t str, tree: &'t SyntaxNode) -> Self {
        Self { path, tree, origins: OnceCell::new(), imports_flask: OnceCell::new() }
    }

    fn origins(&self) -> &Origins {
        self.origins.get_or_init(|| Origins::at(self.tree, self.path))
    }

    fn imports_flask(&self) -> bool {
        *self.imports_flask.get_or_init(|| imports_package(self.tree, FLASK))
    }
}

/// The files of the project, by the dotted name of their module.
struct Project<'t> {
    files: Vec<File<'t>>,
    modules: BTreeMap<String, usize>,
}

impl<'t> Project<'t> {
    fn of(trees: &'t BTreeMap<String, SyntaxNode>) -> Self {
        let files: Vec<File<'t>> = trees.iter().map(|(path, tree)| File::new(path, tree)).collect();
        let modules =
            files.iter().enumerate().filter_map(|(at, file)| Some((module_name(file.path)?, at))).collect();
        Self { files, modules }
    }

    /// The file of a module: the exact name, or the one a source folder prefixes.
    fn module(&self, name: &str) -> Option<&File<'t>> {
        let suffix = format!(".{name}");
        let at = self
            .modules
            .get(name)
            .or_else(|| self.modules.iter().find(|(module, _)| module.ends_with(&suffix)).map(|(_, at)| at))?;
        self.files.get(*at)
    }

    /// Whether the object a dotted name stands for may be a Flask object: Flask supplies it, or a
    /// file of the project binds it to something that may be one. A name no file of the project
    /// binds is unknown, and unknown may be one; another library supplying it is not.
    fn reaches_flask(&self, dotted: &str, depth: usize) -> bool {
        if top(dotted) == FLASK || depth >= DEPTH {
            return true;
        }
        let Some((module, name)) = dotted.rsplit_once('.') else { return false };
        self.module(module).is_some_and(|file| self.binds_flask(file, name, depth))
    }

    fn binds_flask(&self, file: &File<'_>, name: &str, depth: usize) -> bool {
        if top_level_class_bases(file.tree).contains_key(name) {
            return false;
        }
        let origins = file.origins();
        if let Some(callee) = origins.built_from(name) {
            return self.call_may_build_flask(callee);
        }
        origins.imported_as(name).is_none_or(|target| self.reaches_flask(target, depth + 1))
    }

    /// Whether a call of the dotted callable may build a Flask object: Flask's own, or a callable
    /// of the project, which this reading does not follow.
    fn call_may_build_flask(&self, callee: &str) -> bool {
        top(callee) == FLASK || callee.rsplit_once('.').is_some_and(|(module, _)| self.module(module).is_some())
    }
}

/// Whether a parameter annotated `annotation` may be a Flask object: it names a Flask class, or a
/// class the file does not import, which the file leaves unknown.
fn annotated_as_flask(annotation: &str, origins: &Origins) -> bool {
    let name = annotation_name(annotation);
    let root = name.split('.').next().unwrap_or_default();
    !origins.is_imported(root) || is_flask(origins.module_of(root))
}

fn parameter_may_be_flask(root: &str, visit: &Visit<'_>, origins: &Origins) -> bool {
    match parameter_in(visit, root) {
        Some(Declared::Annotated(written)) => annotated_as_flask(&written, origins),
        Some(Declared::Plain) | None => true,
    }
}

/// The names an object is reached by: its root, then the attributes before the setting.
fn receiver(statement: &SyntaxNode) -> Vec<String> {
    let words: Vec<String> = leaves(statement).into_iter().map(text).filter(|word| word != ".").collect();
    let Some((root, rest)) = words.split_first() else { return Vec::new() };
    let attributes = rest.iter().take_while(|word| !SETTINGS.contains(&word.as_str()));
    std::iter::once(root).chain(attributes).cloned().collect()
}

/// Whether the object a setting is assigned on may be a Flask application or its configuration:
/// not when an import or a call of another library supplies it, and, for an object nothing in the
/// file supplies, only in a file that imports Flask.
fn may_be_flask(receiver: &[String], visit: &Visit<'_>, file: &File<'_>, project: &Project<'_>) -> bool {
    let Some(root) = receiver.first() else { return false };
    let origins = file.origins();
    if has_parameter(visit, root) {
        return receiver.len() == 1 && file.imports_flask() && parameter_may_be_flask(root, visit, origins);
    }
    if origins.is_imported(root) {
        return project.reaches_flask(&origins.resolve(&receiver.join(".")), 0);
    }
    if receiver.len() > 1 {
        return false;
    }
    if origins.is_built(root) {
        return is_flask(origins.module_of(root));
    }
    file.imports_flask()
}

/// A setting that is unsafe in production, on a Flask application or its configuration.
pub struct FlaskInsecureConfigCheck {
    message: String,
}

impl FlaskInsecureConfigCheck {
    /// A check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn reports_in(&self, file: &File<'_>, project: &Project<'_>) -> Vec<ProjectMatch> {
        of_kinds(file.tree, &["expr_stmt"])
            .into_iter()
            .filter(|visit| UNSAFE.iter().any(|shape| shape.matches(visit.node)))
            .filter(|visit| may_be_flask(&receiver(visit.node), visit, file, project))
            .map(|visit| ProjectMatch {
                path: file.path.to_owned(),
                span: Some(visit.node.span),
                message: self.message.clone(),
            })
            .collect()
    }
}

impl ProjectCheck for FlaskInsecureConfigCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let project = Project::of(trees);
        project.files.iter().flat_map(|file| self.reports_in(file, &project)).collect()
    }
}
