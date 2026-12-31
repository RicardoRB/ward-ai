//! Pytest calls, decorators and `with` blocks.
use super::batch14::{is_keyword, parse_call, split_arguments};
use super::bodies::own_scope;
use super::helpers::{is_token, of_kinds, unwrap_any};
use super::resolved_calls::{Names, calls, calls_in, keyword_named, no_splat};
use super::statements::{words, body, block_of};
use super::try_statements::{handlers, bound_name};
use super::support::Hit;
use crate::domain::syntax::is_identifier;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text};

/// The dotted path of a decorator and, when it is called, its arguments.
type Parts = (Vec<String>, Option<Vec<Vec<String>>>);

fn decorator_parts(node: &SyntaxNode) -> Option<Parts> {
    let all = words(node);
    let rest = all.strip_prefix(&["@".to_owned()])?;
    let mut path = vec![rest.first().filter(|w| is_identifier(w))?.clone()];
    let mut at = 1;
    while rest.get(at).is_some_and(|w| w == ".") {
        path.push(rest.get(at + 1).filter(|w| is_identifier(w))?.clone());
        at += 2;
    }
    if at == rest.len() {
        return Some((path, None));
    }
    let (arguments, close) = split_arguments(&rest[at..])?;
    (at + close + 1 == rest.len()).then_some((path, Some(arguments)))
}

fn decorators_of(root: &SyntaxNode, unit: &SourceUnit, keep: impl Fn(&str, &[Vec<String>]) -> bool) -> Vec<Hit> {
    let names = Names::of(root, unit);
    of_kinds(root, &["decorator"])
        .into_iter()
        .filter(|v| {
            decorator_parts(v.node).is_some_and(|(path, arguments)| {
                names.resolve(&path).is_some_and(|name| keep(&name, arguments.as_deref().unwrap_or_default()))
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `pytest.fail()` with no message, positional or named.
#[must_use]
pub fn pytest_fail_without_message(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    calls(root, unit, |call, name| {
        name == "pytest.fail"
            && no_splat(call)
            && call.arguments.iter().all(|a| is_keyword(a))
            && !keyword_named(call, &["msg", "reason"])
    })
}

/// A `pytest.yield_fixture` decorator, which pytest deprecated for `pytest.fixture`.
#[must_use]
pub fn pytest_deprecated_yield_fixture(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    decorators_of(root, unit, |name, _| name == "pytest.yield_fixture")
}

/// A `pytest.fixture(...)` decorator that passes an argument by position.
#[must_use]
pub fn pytest_fixture_positional_args(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    decorators_of(root, unit, |name, arguments| {
        name == "pytest.fixture" && arguments.iter().any(|a| !is_keyword(a))
    })
}

fn pytest_with_many_statements(root: &SyntaxNode, unit: &SourceUnit, callee: &str) -> Vec<Hit> {
    let names = Names::of(root, unit);
    of_kinds(root, &["with_stmt"])
        .into_iter()
        .filter(|v| {
            let opens = v.node.children.iter().filter(|c| c.kind == "with_item").any(|item| {
                item.children
                    .first()
                    .and_then(|first| parse_call(unwrap_any(first)))
                    .and_then(|call| names.resolve(&call.path))
                    .is_some_and(|name| name == callee)
            });
            opens && block_of(v.node).is_some_and(|b| body(b).len() > 1)
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A `with pytest.raises(...)` block of more than one statement, where any could raise.
#[must_use]
pub fn pytest_raises_with_multiple_statements(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    pytest_with_many_statements(root, unit, "pytest.raises")
}

/// A `with pytest.warns(...)` block of more than one statement, where any could warn.
#[must_use]
pub fn pytest_warns_with_multiple_statements(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    pytest_with_many_statements(root, unit, "pytest.warns")
}

/// A call of `callee` with a broad class and none of the keywords that narrow what it accepts.
fn too_broad(root: &SyntaxNode, unit: &SourceUnit, callee: &str, narrowing: &[&str], broad: &[&str]) -> Vec<Hit> {
    calls_in(root, unit, |at, call, name| {
        name == callee
            && no_splat(call)
            && !keyword_named(call, narrowing)
            && call.arguments.first().is_some_and(|a| broad.contains(&a.concat().as_str()))
            && !bound_and_inspected(at)
    })
}

/// The call opens a `with ... as name` whose `name` a later statement of the same block reads, so
/// the test looks at the caught exception itself instead of passing for any failure of that class.
fn bound_and_inspected(at: &Visit) -> bool {
    let chain = at.chain();
    let Some(item_at) = chain.iter().rposition(|n| n.kind == "with_item").filter(|i| *i > 0) else {
        return false;
    };
    let (with, item) = (chain[item_at - 1], chain[item_at]);
    let Some(name) = item.children.iter().position(|c| is_token(c, "as")).and_then(|i| item.children.get(i + 1))
    else {
        return false;
    };
    let name = text(name);
    chain[..item_at].iter().rev().find(|n| n.kind == "block").is_some_and(|block| {
        let statements = body(block);
        statements
            .iter()
            .position(|s| std::ptr::eq(*s, with))
            .is_some_and(|i| statements[i + 1..].iter().any(|s| words(s).contains(&name)))
    })
}

/// `pytest.raises` of a broad exception class without a `match` pattern or a `check` function.
#[must_use]
pub fn pytest_raises_too_broad(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let broad = ["BaseException", "Exception", "ValueError", "OSError", "IOError", "EnvironmentError", "socket.error"];
    too_broad(root, unit, "pytest.raises", &["match", "check"], &broad)
}

/// `pytest.warns` of a broad warning class without a `match` pattern.
#[must_use]
pub fn pytest_warns_too_broad(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    too_broad(root, unit, "pytest.warns", &["match"], &["Warning", "UserWarning", "DeprecationWarning"])
}

fn starts_with_lambda(argument: Option<&Vec<String>>) -> bool {
    argument.is_some_and(|a| a.first().is_some_and(|w| w == "lambda"))
}

/// `patch(target, lambda ...)`, which replaces the target with a lambda a mock would describe better.
#[must_use]
pub fn pytest_patch_with_lambda(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    calls(root, unit, |call, name| {
        let at = match name {
            "unittest.mock.patch" | "mock.patch" => 1,
            "unittest.mock.patch.object" | "mock.patch.object" => 2,
            _ => return false,
        };
        let positional = call.arguments.iter().filter(|a| !is_keyword(a)).nth(at);
        let named = call.arguments.iter().find(|a| is_keyword(a) && a[0] == "new").map(|a| a[2..].to_vec());
        starts_with_lambda(positional) || starts_with_lambda(named.as_ref())
    })
}

/// A `parametrize` list that holds the same case twice.
#[must_use]
pub fn pytest_duplicate_parametrize_test_cases(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    calls(root, unit, |call, name| {
        name == "pytest.mark.parametrize"
            && call.arguments.get(1).filter(|a| !is_keyword(a)).is_some_and(|values| {
                let Some((cases, _)) = split_arguments(values).filter(|_| matches!(values[0].as_str(), "[" | "(")) else {
                    return false;
                };
                let mut seen = BTreeSet::new();
                cases.iter().filter(|c| !c.is_empty()).any(|c| !seen.insert(c.concat()))
            })
    })
}

/// An `assert` on the caught exception inside an `except` block, which `pytest.raises` checks.
#[must_use]
pub fn pytest_assert_in_except(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .flat_map(|v| {
            handlers(v.node)
                .into_iter()
                .filter_map(|(clause, block)| bound_name(clause).map(|name| (name, block)))
                .flat_map(|(name, block)| {
                    own_scope(block, &["assert_stmt"])
                        .into_iter()
                        .filter(|a| words(a).contains(&name))
                        .map(|a| Hit::at(a.span))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
