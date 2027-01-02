//! Arrays built for a variadic argument that needs none.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    FactKind, UnitTypeFacts,
};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

const CREATOR: &str = "creator";

const PRIMITIVES: [&str; 8] = [
    "boolean", "byte", "char", "short", "int", "long", "float", "double",
];

fn same_array(
    element: &str,
    depth: usize,
    expected: &ward_analysis_api::domain::types::TypeRef,
) -> bool {
    depth == expected.array_depth && (!PRIMITIVES.contains(&element) || element == expected.name)
}

fn varargs_array_creator<'a>(
    call: &'a SyntaxNode,
    types: &UnitTypeFacts,
    array: &Builtin,
) -> Option<&'a SyntaxNode> {
    let target = types.call_target(&call.span).filter(|t| t.is_varargs && !types.varargs_array_needed(&call.span))?;
    let arguments = crate::domain::checks::call_readers::call_arguments(call);
    if arguments.len() != target.parameters.len() {
        return None;
    }
    let (expected, before) = target.parameters.split_last()?;
    // `<T> f(T[] first, T... rest)`: the type of the array takes part in the choice of `T`.
    if !target.type_parameters.is_empty() && before.contains(expected) {
        return None;
    }
    let last = arguments.last()?;
    let found = array.captures(&text(last))?;
    same_array(found.text(1), found.text(2).len() / 2, expected)
        .then(|| last.children.iter().find(|child| child.kind == CREATOR))?
}

/// Reports an array with an initializer passed as the variadic argument, unless the call needs it:
/// without the array it would be ambiguous or reach another method, a lone `null` or array
/// element would be the whole array, or a type parameter could get another type.
pub fn unnecessary_varargs_array() -> TypedFind {
    let array = pattern("^new([^\\[(]+)((?:\\[\\])+)\\{");
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| varargs_array_creator(visit.node, types, &array))
            .map(|creator| creator.span)
            .collect()
    })
}

/// What `unnecessary-varargs-array` reads.
#[must_use]
pub fn varargs_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}
