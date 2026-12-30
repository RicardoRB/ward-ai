//! The rules that propose a newer API or syntax. Each reports only where every target that may
//! compile the code has the form, by the runtime and the C# version of the project, also in the
//! branches that `#if` keeps for newer targets; where the project or one of its targets is not
//! known they report nothing.

mod code;
mod form;
mod lines;
mod target;

pub use code::{ConditionalCode, Directive, DirectiveKind};
pub use form::Form;

use lines::Compiled;
use std::collections::BTreeSet;
use std::sync::Arc;
use target::Target;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, BuildTargets, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The check `shapes` of a rule, limited to where the project can use `form`.
pub struct NewerForm {
    shapes: Box<dyn RuleCheck>,
    form: Form,
    code: Arc<dyn ConditionalCode>,
}

/// The targets of a project and the C# version each compiles with.
struct Build {
    targets: Vec<Target>,
    /// The major version for each target; none when the project does not tell it.
    languages: Vec<Option<u32>>,
}

impl Build {
    /// The build of `project`; none when it names no target or one that is not known.
    fn of(project: &BuildTargets) -> Option<Self> {
        let targets: Vec<Target> = project.target_frameworks.iter().map(|moniker| Target::of(moniker)).collect::<Option<_>>()?;
        let languages = targets.iter().map(|target| language(project.lang_version.as_deref(), *target, &targets)).collect();
        (!targets.is_empty()).then_some(Self { targets, languages })
    }

    /// Whether every target of `compiling`, one at least, has `form` for the code `reported`.
    fn has(&self, form: Form, compiling: &[bool], reported: &str) -> bool {
        let able = |at: usize| form.in_runtime(self.targets[at], reported) && form.language().is_none_or(|since| self.languages[at].is_some_and(|version| version >= since));
        compiling.contains(&true) && (0..self.targets.len()).all(|at| !compiling[at] || able(at))
    }
}

/// The major version of C# that compiles `target`: the written `LangVersion`, else the default of
/// the target. `latest` and `preview` are at least what building the newest target needs.
fn language(written: Option<&str>, target: Target, targets: &[Target]) -> Option<u32> {
    let Some(written) = written.map(|written| written.trim().to_ascii_lowercase()) else { return Some(target.default_language()) };
    match written.as_str() {
        "default" => Some(target.default_language()),
        "latest" | "latestmajor" | "preview" => targets.iter().map(|target| target.default_language()).max(),
        number if !number.contains("$(") => number.split('.').next()?.parse().ok(),
        _ => None,
    }
}

impl NewerForm {
    /// `shapes` limited to `form`, reading the directives through `code`.
    #[must_use]
    pub fn new(shapes: Box<dyn RuleCheck>, form: Form, code: Arc<dyn ConditionalCode>) -> Self {
        Self { shapes, form, code }
    }

    fn held(&self, unit: &SourceUnit, build: &Build, compiled: &Compiled, found: &RuleMatch) -> bool {
        let Some(range) = found.span.and_then(|span| span.byte_range(unit.text())) else { return false };
        build.has(self.form, compiled.at(range.start), unit.text().get(range).unwrap_or_default())
    }

    /// The matches in the branches that the parse left out and a target with the form compiles.
    fn in_branches(&self, unit: &SourceUnit, build: &Build, compiled: &Compiled, seen: &[RuleMatch]) -> Vec<RuleMatch> {
        let builds: BTreeSet<Vec<String>> = build.targets.iter().map(|target| target.symbols()).collect();
        let mut known: BTreeSet<usize> = seen.iter().filter_map(|found| found.span.map(|span| span.start_offset())).collect();
        let mut added = Vec::new();
        for symbols in builds {
            let Some(tree) = self.code.tree(unit.text(), &symbols) else { continue };
            for found in self.shapes.matches(&tree, unit) {
                if self.held(unit, build, compiled, &found) && found.span.is_some_and(|span| known.insert(span.start_offset())) {
                    added.push(found);
                }
            }
        }
        added
    }
}

impl RuleCheck for NewerForm {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.shapes.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["compilation_unit"], &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let Some(build) = types.build().and_then(Build::of) else { return Vec::new() };
        let conditional = unit.text().contains("#if");
        let directives = if conditional { self.code.directives(unit.text()) } else { Vec::new() };
        let compiled = Compiled::new(self.code.as_ref(), &directives, &build.targets);
        let all = self.shapes.matches(root, unit);
        let mut found: Vec<RuleMatch> = all.iter().filter(|found| self.held(unit, &build, &compiled, found)).cloned().collect();
        if conditional {
            found.extend(self.in_branches(unit, &build, &compiled, &all));
            found.sort_by_key(|found| found.span.map(|span| span.start_offset()));
        }
        found
    }
}
