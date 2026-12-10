//! Checks of calls that name a type the call target already fixes: a static import through a
//! subtype of the declaring class, and an explicit type argument that inference gives anyway.
use super::support::{Hit, TypedHitFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const OBJECT: &str = "java.lang.Object";

/// What both checks read: expressions with their call targets, and argument types.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

/// The finder of the `non-canonical-static-import` check: `{value}` is the declaring type.
pub fn non_canonical_static_import() -> TypedHitFind {
    let import = pattern("^importstatic([\\w.]+)\\.(\\w+);?$");
    Box::new(move |root, types| {
        let calls: Vec<&SyntaxNode> = visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .map(|visit| visit.node)
            .collect();
        visits(root, &|kind| kind == "importDeclaration")
            .iter()
            .filter_map(|visit| {
                let written = text(visit.node);
                let found = import.captures(&written)?;
                declaring_elsewhere(&calls, types, found.text(1), found.text(2))
                    .map(|declaring| Hit::with(visit.node.span, declaring))
            })
            .collect()
    })
}

fn declaring_elsewhere(
    calls: &[&SyntaxNode],
    types: &UnitTypeFacts,
    class: &str,
    method: &str,
) -> Option<String> {
    let prefix = format!("{method}(");
    calls
        .iter()
        .filter(|call| text(call).starts_with(&prefix))
        .filter_map(|call| types.call_target(&call.span))
        .filter(|target| target.is_static && target.name == method)
        .filter_map(|target| target.declaring_type.as_ref())
        .map(|declaring| declaring.name.clone())
        .find(|declaring| declaring != class)
}

/// The finder of the `unnecessary-type-argument` check: `{value}` is the type argument.
pub fn unnecessary_type_argument() -> TypedHitFind {
    let explicit = pattern("^[\\w.]*\\.<([\\w.]+)>\\w+\\(");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter_map(|visit| {
                let written = text(visit.node);
                let argument = explicit.captures(&written)?.text(1).to_owned();
                let target = types.call_target(&visit.node.span)?;
                redundant(visit.node, target, &argument, types)
                    .then(|| Hit::with(visit.node.span, argument))
            })
            .collect()
    })
}

fn redundant(call: &SyntaxNode, target: &CallTarget, written: &str, types: &UnitTypeFacts) -> bool {
    let [variable] = target.type_parameters.as_slice() else {
        return false;
    };
    let arguments = explicit_arguments(call);
    if arguments.len() != target.parameters.len() {
        return false;
    }
    let named = target.parameters.iter().any(|parameter| parameter.name == *variable);
    // The facts of a compiler erase a type variable to its bound; the variable's own parameters
    // are then the ones erased to Object, and all of them must carry the written type.
    let of_variable = |name: &str| if named { name == variable } else { name == OBJECT };
    let positions: Vec<usize> = (0..arguments.len())
        .filter(|index| {
            let parameter = &target.parameters[*index];
            parameter.array_depth == 0 && of_variable(&parameter.name)
        })
        .collect();
    !positions.is_empty()
        && positions.iter().all(|index| {
            types.type_of(&arguments[*index].span).is_some_and(|given| {
                given.array_depth == 0
                    && !given.primitive
                    && (given.name == written || given.name.ends_with(&format!(".{written}")))
            })
        })
}

fn explicit_arguments(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(call)
        .into_iter()
        .find(|node| node.kind == "explicitGenericInvocation")
        .and_then(|invocation| {
            all_descendants(invocation)
                .into_iter()
                .find(|node| node.kind == "expressionList")
        })
        .map(|list| list.children.iter().filter(|n| n.kind == EXPRESSION).collect())
        .unwrap_or_default()
}
