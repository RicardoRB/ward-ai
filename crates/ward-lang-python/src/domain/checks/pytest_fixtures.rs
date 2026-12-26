//! Pytest fixtures and test functions: marks, yields and parameter defaults.
use super::bodies::own_scope;
use super::helpers::{decorator_names, of_kinds};
use super::shapes::statements;
use super::support::Hit;
use super::statement_readers::{is_token, imports};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The `decorated` nodes of a file that imports `pytest`, with their function.
fn pytest_functions(root: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    if !imports(root, "pytest") {
        return Vec::new();
    }
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter_map(|visit| Some((visit.node, *own_scope(visit.node, &["funcdef"]).first()?)))
        .collect()
}

fn is_fixture(decorated: &SyntaxNode) -> bool {
    decorator_names(decorated).iter().any(|name| name == "pytest.fixture")
}

/// The decorators of `decorated` that are `pytest.mark.<mark>`, called or not.
fn marks<'t>(decorated: &'t SyntaxNode, mark: &str) -> Vec<&'t SyntaxNode> {
    own_scope(decorated, &["decorator"])
        .into_iter()
        .filter(|decorator| {
            let source = text(decorator);
            let name = source.strip_prefix('@').unwrap_or(&source);
            name.split('(').next().map(str::trim) == Some(format!("pytest.mark.{mark}").as_str())
        })
        .collect()
}

fn fixtures_marked(root: &SyntaxNode, mark: &str) -> Vec<Hit> {
    pytest_functions(root)
        .into_iter()
        .filter(|(decorated, _)| is_fixture(decorated))
        .flat_map(|(decorated, _)| marks(decorated, mark).into_iter().map(|d| Hit::at(d.span)).collect::<Vec<_>>())
        .collect()
}

/// A fixture marked with `usefixtures`, which a fixture cannot use.
#[must_use]
pub fn pytest_erroneous_use_fixtures_on_fixture(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    fixtures_marked(root, "usefixtures")
}

/// A fixture marked with `asyncio`, which only tests need.
#[must_use]
pub fn pytest_unnecessary_asyncio_mark_on_fixture(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    fixtures_marked(root, "asyncio")
}

/// A fixture whose only `yield` is its last statement, so nothing runs after it.
#[must_use]
pub fn pytest_useless_yield_fixture(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    pytest_functions(root)
        .into_iter()
        .filter(|(decorated, _)| is_fixture(decorated))
        .filter_map(|(_, function)| {
            let yields = own_scope(function, &["yield_expr"]);
            let [only] = yields.as_slice() else { return None };
            let block = function.children.iter().find(|c| c.kind == "block")?;
            let last = *statements(block).last()?;
            // A yield nested in `with`, `try` or a loop has its teardown there, and `yield from` runs the teardown of the generator it delegates to.
            let bare = last.span.start_offset() == only.span.start_offset() && !leaves(only).get(1).is_some_and(|word| text(word) == "from");
            (bare && within_span(last.span, only.span)).then(|| Hit::at(only.span))
        })
        .collect()
}

fn within_span(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// A test function with a parameter that has a default value, which pytest ignores.
#[must_use]
pub fn pytest_parameter_with_default_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if !imports(root, "pytest") {
        return Vec::new();
    }
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| {
            let tested = visit.node.children.get(1).is_some_and(|name| text(name).starts_with("test"));
            let defaults = visit.node.children.iter().find(|c| c.kind == "parameters").is_some_and(|parameters| {
                of_kinds(parameters, &["typedargslist"]).into_iter().any(|list| list.node.children.iter().any(|c| is_token(c, "=")))
            });
            tested && defaults
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
