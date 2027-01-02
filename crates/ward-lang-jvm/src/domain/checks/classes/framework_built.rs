//! Whether something other than the class's own code builds a class with private constructors.
use crate::domain::checks::jnodes::{annotation_simple_name, annotation_texts, kid, kids};
use crate::domain::checks::scope::foreign_annotation;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::Visit;

/// The annotations of a constructor that a framework calls or a builder goes through.
const ON_CONSTRUCTOR: [&str; 4] = ["Autowired", "Inject", "Builder", "SuperBuilder"];
/// The annotations of a class that generate a way to build it, or forbid one.
const ON_CLASS: [&str; 7] =
    ["AllArgsConstructor", "RequiredArgsConstructor", "Data", "Value", "Builder", "SuperBuilder", "UtilityClass"];

/// Whether the class at `visit` is nested, where the class around it builds it, or carries an
/// annotation of a framework or a generator, or has a constructor that does.
pub(crate) fn framework_built(root: &SyntaxNode, visit: &Visit<'_>) -> bool {
    let Some(declaration) = visit.ancestors.last().filter(|a| a.kind == "typeDeclaration") else {
        return true;
    };
    let marked = |holder: &SyntaxNode, names: &[&str]| {
        annotation_texts(holder)
            .iter()
            .filter(|written| !foreign_annotation(root, written))
            .any(|written| names.contains(&annotation_simple_name(written)))
    };
    marked(declaration, &ON_CLASS)
        || kid(visit.node, "classBody")
            .map(|body| kids(body, "classBodyDeclaration"))
            .unwrap_or_default()
            .into_iter()
            .filter(|member| {
                kid(member, "memberDeclaration").is_some_and(|m| kid(m, "constructorDeclaration").is_some())
            })
            .any(|member| marked(member, &ON_CONSTRUCTOR))
}
