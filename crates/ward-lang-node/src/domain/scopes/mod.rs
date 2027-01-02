//! The lexical scopes of a TypeScript or JavaScript file. Imports are read from the tokens, so
//! `import type` and type-only specifiers bind type-only names. A `with` statement and a call of
//! `eval` make a scope open. The names of a `/* global */` comment, and in a test file the globals
//! of the test frameworks and the runtime the nearest project config declares, are builtins of the
//! file. The analysis also says which JSX runtime a file uses.

mod expressions;
mod functions;
mod globals;
mod imports;
mod jsx_runtime;
mod module_system;
mod names;
mod runtime;
mod statements;
mod types;
mod walk;

pub use globals::{comment_globals, flow_declarations, test_globals};
use imports::ImportScan;
use jsx_runtime::JsxRuntimes;
use module_system::ModuleSystems;
use runtime::RuntimeGlobals;
use std::collections::BTreeSet;
use std::sync::Arc;
use walk::Walk;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ProjectContext, ScopeAnalysis};
use ward_analysis_api::domain::scope::{
    BUILTIN_ID, Binding, BindingFlag, BindingKind, ClassScopes, ImportOrigin, NameReference, ScopeBuilder, ScopeKind, UnitScopes,
};

/// The imported names of `tree` as `(local, member, module)`, as 0.12.x `NodeImportBindings` gives
/// them.
#[must_use]
pub fn import_bindings(tree: &SyntaxNode) -> Vec<(String, String, String)> {
    ImportScan::of(tree)
        .bindings
        .into_iter()
        .map(|binding| (crate::domain::syntax::text(binding.local), binding.member, binding.specifier))
        .collect()
}

/// A builtin that no file can name, which the scopes of a TypeScript file declare when the compiler
/// takes it as CommonJS under `verbatimModuleSyntax`, for the rule that would ask for ES syntax.
pub const VERBATIM_COMMONJS: &str = "#verbatim-commonjs";

/// A builtin that no file can name, which the scopes of a TypeScript file declare when the compiler
/// emits decorator metadata for it.
pub const DECORATOR_METADATA: &str = "#decorator-metadata";

/// The scopes of TypeScript and JavaScript files, over the globals of their environments.
#[derive(Clone)]
pub struct NodeScopes {
    builtins: Arc<dyn BuiltinNames>,
    runtimes: Arc<RuntimeGlobals>,
    jsx: Arc<JsxRuntimes>,
    modules: Arc<ModuleSystems>,
}

/// The names that the text of `unit` declares and its tree does not show: those of its
/// `/* global */` comments and, in JavaScript, of its Flow `declare` statements.
#[must_use]
pub fn declared_names(unit: &SourceUnit) -> BTreeSet<String> {
    let mut names = comment_globals(unit.text());
    if unit.language() == AnalysisLanguage::JavaScript {
        names.extend(flow_declarations(unit.text()));
    }
    names
}

impl NodeScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self {
            builtins,
            runtimes: Arc::new(RuntimeGlobals::default()),
            jsx: Arc::new(JsxRuntimes::default()),
            modules: Arc::new(ModuleSystems::default()),
        }
    }

    /// The scopes of `tree`, the tree of the file at `path`, whose text declares `globals` (see
    /// [`declared_names`]).
    pub(crate) fn analyze_declaring(&self, path: &str, language: AnalysisLanguage, mut globals: BTreeSet<String>, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let mut builder = ScopeBuilder::new(tree.span, ClassScopes::Visible);
        globals.extend(test_globals(path));
        globals.extend(self.runtimes.of(path).into_iter().map(str::to_owned));
        if language != AnalysisLanguage::JavaScript {
            if self.modules.is_verbatim_commonjs(path) {
                globals.insert(VERBATIM_COMMONJS.to_owned());
            }
            if self.modules.emits_decorator_metadata(path) {
                globals.insert(DECORATOR_METADATA.to_owned());
            }
        }
        for name in &globals {
            builder.declare_in(
                BUILTIN_ID,
                name,
                BindingKind::Builtin,
                Span::NOWHERE,
                BTreeSet::new(),
            );
        }
        let imports = ImportScan::of(tree);
        for binding in &imports.bindings {
            let flags = if binding.type_only {
                BTreeSet::from([BindingFlag::TypeOnly])
            } else {
                BTreeSet::new()
            };
            let origin = ImportOrigin {
                specifier: binding.specifier.clone(),
                member: binding.member.clone(),
                site: binding.site,
            };
            builder.declare_import(
                &crate::domain::syntax::text(binding.local),
                binding.local.span,
                origin,
                flags,
            );
        }
        let mut walk = Walk::new(builder, imports.sites);
        walk.visit(tree);
        let scopes = walk.finish();
        if path.to_ascii_lowercase().ends_with(".vue") {
            return Arc::new(read_by_template(&scopes));
        }
        Arc::new(scopes)
    }
}

impl ScopeAnalysis for NodeScopes {
    fn analyze(&self, unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        self.analyze_declaring(unit.path(), unit.language(), declared_names(unit), tree)
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn ScopeAnalysis>> {
        Some(Arc::new(Self {
            builtins: Arc::clone(&self.builtins),
            runtimes: Arc::new(RuntimeGlobals::read(&project.files)),
            jsx: Arc::new(JsxRuntimes::read(&project.files)),
            modules: Arc::new(ModuleSystems::read(&project.files)),
        }))
    }

    fn project_digest(&self) -> String {
        let mut digest = self.runtimes.digest();
        for (kind, part) in [("jsx", self.jsx.digest()), ("modules", self.modules.digest())] {
            if !part.is_empty() {
                digest = format!("{digest}|{kind}={part}");
            }
        }
        digest
    }

    fn creates_dom_from_jsx(&self, unit: &SourceUnit, tree: &SyntaxNode) -> bool {
        self.jsx.creates_dom(unit, tree)
    }
}

/// The scopes of a component with every module-level name marked as exported: the template of a
/// Vue component, which the script view blanks, reads the names its `<script setup>` declares, so
/// no rule may call one of them unused.
fn read_by_template(scopes: &UnitScopes) -> UnitScopes {
    let marked = |binding: &Binding| {
        let mut binding = binding.clone();
        if binding.kind != BindingKind::Builtin && scopes.scopes().get(binding.scope).is_some_and(|scope| scope.kind == ScopeKind::Module) {
            binding.flags.insert(BindingFlag::Exported);
        }
        binding
    };
    let mut all = scopes.scopes().to_vec();
    for scope in &mut all {
        scope.bindings = scope.bindings.iter().map(marked).collect();
    }
    let references = scopes
        .references()
        .iter()
        .map(|reference| NameReference { resolved: reference.resolved.as_ref().map(marked), ..reference.clone() })
        .collect();
    UnitScopes::new(all, references)
}
