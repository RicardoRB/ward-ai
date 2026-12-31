//! The places where a shape of a rule is right about the form and wrong about the fault: each rule
//! page documents them, and a rule body names one with `check = "csharp-unless"`, `of = "<check>"`
//! and `unless = "<name>"`. An exemption that needs a type the facts do not give does not apply.

mod compared;
mod declaration;
mod test_method;

use super::query::{path_to, translated};
use super::scopes::CSharpScopes;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// One reason not to report a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exemption {
    /// The value is only compared or removed from a set of flags, never used.
    ComparedOnly,
    /// Every value the rule looks for on the line is only compared.
    ComparedOnlyOfTheLine,
    /// A method of the class that the `Dispose` override calls disposes the base.
    BaseDisposeInHelper,
    /// The expression runs once: in a static initializer or a static constructor.
    RunsOnce,
    /// The text is made of constants alone.
    ConstantText,
    /// Another class of the project derives from the attribute.
    DerivedAttribute,
    /// The property belongs to an attribute class.
    AttributeProperty,
    /// The code is translated by a query provider, not run.
    Translated,
    /// The name is that of a test method.
    TestMethodName,
}

impl Exemption {
    /// The exemption a rule body names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "compared-only" => Self::ComparedOnly,
            "compared-only-of-the-line" => Self::ComparedOnlyOfTheLine,
            "base-dispose-in-helper" => Self::BaseDisposeInHelper,
            "runs-once" => Self::RunsOnce,
            "constant-text" => Self::ConstantText,
            "derived-attribute" => Self::DerivedAttribute,
            "attribute-property" => Self::AttributeProperty,
            "translated" => Self::Translated,
            "test-method-name" => Self::TestMethodName,
            _ => return None,
        })
    }

    /// The facts the exemption reads, when it reads any.
    fn need(self) -> Option<FactNeed> {
        let (kinds, facts): (&'static [&'static str], &'static [FactKind]) = match self {
            Self::DerivedAttribute | Self::AttributeProperty | Self::TestMethodName => (&["class_declaration"], &[FactKind::Members]),
            Self::Translated => (&["primary_expression", "expression"], &[FactKind::Type]),
            Self::ComparedOnly | Self::ComparedOnlyOfTheLine | Self::BaseDisposeInHelper | Self::RunsOnce | Self::ConstantText => return None,
        };
        Some(FactNeed::of(kinds, facts))
    }
}

/// The check `shapes` of a rule without the matches that `exemption` covers.
pub struct Exempted {
    shapes: Box<dyn RuleCheck>,
    exemption: Exemption,
}

impl Exempted {
    #[must_use]
    pub fn new(shapes: Box<dyn RuleCheck>, exemption: Exemption) -> Self {
        Self { shapes, exemption }
    }

    fn kept(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = self.shapes.matches(root, unit);
        if found.is_empty() {
            return found;
        }
        // Resolving the names of a file is done once for all its matches.
        let constants = (self.exemption == Exemption::ConstantText).then(|| declaration::constants(&CSharpScopes::of(root)));
        found.retain(|one| {
            let Some(span) = one.span else { return true };
            // A match of a text pattern is read from where it starts: its end may lie past the node.
            let span = if matches!(self.exemption, Exemption::ComparedOnly | Exemption::ComparedOnlyOfTheLine) { start_of(&span) } else { span };
            let path = path_to(root, &span);
            !match self.exemption {
                Exemption::ComparedOnly => compared::only(&path),
                Exemption::ComparedOnlyOfTheLine => compared::every_one_of_the_line(root, &span, unit.text().lines().nth(span.start_line() - 1).unwrap_or_default()),
                Exemption::BaseDisposeInHelper => declaration::base_disposed_in_helper(&path),
                Exemption::RunsOnce => declaration::runs_once(&path),
                Exemption::ConstantText => constants.as_ref().is_some_and(|constants| declaration::constant_text(&path, constants)),
                Exemption::DerivedAttribute => declaration::derived(&path, types),
                Exemption::AttributeProperty => declaration::in_attribute_class(&path, types),
                Exemption::Translated => translated(&path, types),
                Exemption::TestMethodName => test_method::names_one(root, &path, types),
            }
        });
        found
    }
}

/// The first character of `span`.
fn start_of(span: &Span) -> Span {
    let (line, column, offset) = (span.start_line(), span.start_column(), span.start_offset());
    Span::new(line, column, line, column, offset, offset + 1).unwrap_or(*span)
}

impl RuleCheck for Exempted {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.kept(root, unit, &UnitTypeFacts::default())
    }

    fn needs(&self) -> FactNeed {
        self.exemption.need().unwrap_or_else(|| self.shapes.needs())
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.kept(root, unit, types)
    }
}
