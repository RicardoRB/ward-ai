//! The rules that propose a newer API or syntax. Each reports only where every target that may
//! compile the code has the form, by the runtime and the C# version of the project, also in the
//! branches that `#if` keeps for newer targets; where the project or one of its targets is not
//! known they report nothing.

mod code;
mod declared;
mod form;
mod lines;
mod offsets;
mod operand;
mod target;
mod whole;

pub use code::{ConditionalCode, Directive, DirectiveKind};
pub use form::Form;

use declared::Declarations;
use lines::Compiled;
use offsets::Offsets;
use operand::Match;
use std::collections::BTreeSet;
use std::sync::Arc;
use target::Target;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, BuildTargets, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The lowest C# version that compiles a project built as `build`, by its major number; none when
/// the project does not tell it: a computed or conditional `LangVersion`, or targets it does not
/// name where it writes no number.
#[must_use]
pub fn lowest_language(build: &BuildTargets) -> Option<u32> {
    if let Some(written) = build.lang_version.as_deref().and_then(major) {
        return Some(written);
    }
    Build::of(build)?.languages.into_iter().collect::<Option<Vec<_>>>()?.into_iter().min()
}

/// The oldest C# that `latest` and `preview` can name in a project that builds today.
const LATEST_AT_LEAST: u32 = 10;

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
        // Any compiler that reads these words has C# 10; a newer form needs a target that says so.
        "latest" | "latestmajor" | "preview" => targets.iter().map(|target| target.default_language()).max().map(|version| version.max(LATEST_AT_LEAST)),
        number => major(number),
    }
}

/// The major version that `written` names as a number, such as 12 for `12.0`; none for anything
/// else, a computed value among it.
fn major(written: &str) -> Option<u32> {
    let number = written.trim();
    (!number.contains("$(")).then(|| number.split('.').next()?.parse().ok())?
}

impl NewerForm {
    /// `shapes` limited to `form`, reading the directives through `code`.
    #[must_use]
    pub fn new(shapes: Box<dyn RuleCheck>, form: Form, code: Arc<dyn ConditionalCode>) -> Self {
        Self { shapes, form, code }
    }

    fn held(&self, offsets: &Offsets<'_>, build: &Build, compiled: &Compiled, found: &RuleMatch) -> bool {
        let Some(range) = found.span.and_then(|span| offsets.range(&span)) else { return false };
        let reported = offsets.text().get(range.clone()).unwrap_or_default();
        compiled.at(range.start).is_some_and(|compiling| build.has(self.form, compiling, reported))
    }

    /// The matches of the whole file, in order: those of the parsed lines and those in the branches
    /// that the parse left out and some target compiles.
    fn everywhere(&self, root: &SyntaxNode, unit: &SourceUnit, offsets: &Offsets<'_>, build: &Build, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = self.written(root, unit, offsets, types);
        if !unit.text().contains("#if") {
            return found;
        }
        let builds: BTreeSet<Vec<String>> = build.targets.iter().map(|target| target.symbols()).collect();
        let mut known: BTreeSet<usize> = found.iter().filter_map(start).collect();
        // The facts are of the parsed lines: a branch is read from what the file writes.
        let unknown = UnitTypeFacts::default();
        for tree in self.code.branches(unit.text(), &builds.into_iter().collect::<Vec<_>>()).iter() {
            found.extend(self.written(tree, unit, offsets, &unknown).into_iter().filter(|found| start(found).is_some_and(|at| known.insert(at))));
        }
        found.sort_by_key(start);
        found
    }

    /// The matches in `tree` whose code the newer form takes.
    fn written(&self, tree: &SyntaxNode, unit: &SourceUnit, offsets: &Offsets<'_>, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let declarations = Declarations::new(tree, offsets);
        let mut found = self.shapes.matches(tree, unit);
        found.retain(|found| self.takes(tree, offsets, &declarations, types, found));
        found
    }

    fn takes(&self, tree: &SyntaxNode, offsets: &Offsets<'_>, declarations: &Declarations<'_>, types: &UnitTypeFacts, found: &RuleMatch) -> bool {
        let Some(span) = found.span else { return false };
        let Some(range) = offsets.range(&span) else { return false };
        let reported = offsets.text().get(range).unwrap_or_default();
        // The value is the last thing written in the call.
        let declared = |value: &str, written: &str| {
            reported.rfind(value).and_then(|at| reported.get(..at)).is_some_and(|before| declarations.has_type(span.start_offset() + before.chars().count(), written))
        };
        self.form.fits(reported, &declared) && Match { root: tree, span, reported, types, declarations }.accepts(self.form)
    }

    /// Whether the form can be written where the rule found it: a file-scoped namespace only for
    /// the one namespace that holds all of its file.
    fn placed(&self, offsets: &Offsets<'_>, found: &[RuleMatch]) -> bool {
        if self.form != Form::FileScopedNamespace {
            return true;
        }
        let [only] = found else { return false };
        only.span.and_then(|span| offsets.range(&span)).is_some_and(|range| whole::holds_the_file(offsets.text(), &range))
    }
}

fn start(found: &RuleMatch) -> Option<usize> {
    found.span.map(|span| span.start_offset())
}

impl RuleCheck for NewerForm {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.shapes.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        // The forms that read the type of an operand, or whether code becomes an expression tree.
        let kinds: &[&str] = match self.form {
            Form::Utf8Literal | Form::IndexFromEnd | Form::RangeGuard => &["compilation_unit", "expression", "operator_expression", "primary_expression", "simple_name"],
            Form::FileScopedNamespace | Form::ArrayEmpty | Form::EnumGeneric => &["compilation_unit"],
        };
        FactNeed::of(kinds, &[FactKind::Type])
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let Some(build) = types.build().and_then(Build::of) else { return Vec::new() };
        let offsets = Offsets::new(unit.text());
        let found = self.everywhere(root, unit, &offsets, &build, types);
        if !self.placed(&offsets, &found) {
            return Vec::new();
        }
        let directives = if unit.text().contains("#if") { self.code.directives(unit.text()) } else { Vec::new() };
        let compiled = Compiled::new(self.code.as_ref(), &directives, &build.targets);
        found.into_iter().filter(|found| self.held(&offsets, &build, &compiled, found)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computed_language_version_is_no_version_whatever_it_starts_with() {
        let build = |lang: &str| BuildTargets { target_frameworks: vec!["net10.0".to_owned()], lang_version: Some(lang.to_owned()) };
        assert_eq!(lowest_language(&build("14.0")), Some(14));
        assert_eq!(lowest_language(&build("14.$(Minor)")), None);
        assert_eq!(lowest_language(&build("$(Lang)")), None);
    }
}
