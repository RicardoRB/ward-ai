//! Pytest calls and decorators, exception handling, boolean and comparison shapes, and class
//! bodies: checks that read the statements of a block and the calls the imports of a file resolve.
use super::batch14::{Call, is_keyword, is_splat, parse_call, rebound, resolve, split_arguments};
use super::bodies::own_scope;
use super::helpers::{
    MethodSignature, bare_name, binding_targets, decorated_with, decorator_names, is_token,
    module_definitions, of_kinds, unwrap_any,
};
use super::support::Hit;
use crate::domain::flow::{Aliases, import_aliases};
use crate::domain::syntax::is_identifier;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaves, text};

// ---- reading blocks and names ----

fn words(node: &SyntaxNode) -> Vec<String> {
    leaves(node)
        .into_iter()
        .filter(|l| !matches!(l.kind.as_str(), "NEWLINE" | "INDENT" | "DEDENT"))
        .map(text)
        .collect()
}

fn peel(mut node: &SyntaxNode) -> &SyntaxNode {
    while matches!(node.kind.as_str(), "stmt" | "compound_stmt" | "simple_stmt" | "flow_stmt")
        && node.children.len() == 1
    {
        node = &node.children[0];
    }
    node
}

fn flatten<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    match node.kind.as_str() {
        "simple_stmts" => out.extend(node.children.iter().filter(|c| c.kind == "simple_stmt").map(peel)),
        "stmt" if node.children.len() == 1 && node.children[0].kind == "simple_stmts" => flatten(&node.children[0], out),
        _ => out.push(peel(node)),
    }
}

/// The statements directly in `block`, each peeled to its own node (`return_stmt`, `if_stmt`, ...).
pub(super) fn body(block: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in block.children.iter().filter(|c| matches!(c.kind.as_str(), "stmt" | "simple_stmts")) {
        flatten(child, &mut out);
    }
    out
}

fn block_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().find(|c| c.kind == "block")
}

fn has_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| is_token(c, word))
}

/// The aliases of a file's imports and its own top-level names, to resolve a dotted path.
struct Names {
    aliases: Aliases,
    defined: BTreeSet<String>,
}

impl Names {
    fn of(root: &SyntaxNode, unit: &SourceUnit) -> Self {
        Self {
            aliases: import_aliases(root, Some(unit.path())),
            defined: module_definitions(root).into_keys().collect(),
        }
    }

    fn resolve(&self, path: &[String]) -> Option<String> {
        resolve(path, &self.aliases, &self.defined)
    }
}

/// Each call whose resolved callee and arguments `keep` accepts.
fn calls(root: &SyntaxNode, unit: &SourceUnit, keep: impl Fn(&Call, &str) -> bool) -> Vec<Hit> {
    calls_in(root, unit, |_, call, name| keep(call, name))
}

/// Like `calls`, and `keep` also sees where the call stands.
fn calls_in<'t>(
    root: &'t SyntaxNode,
    unit: &SourceUnit,
    keep: impl Fn(&Visit<'t>, &Call, &str) -> bool,
) -> Vec<Hit> {
    let names = Names::of(root, unit);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v: &Visit<'t>| {
            parse_call(v.node).is_some_and(|call| {
                names.resolve(&call.path).is_some_and(|name| !rebound(v, &call.path) && keep(v, &call, &name))
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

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

fn keyword_named(call: &Call, names: &[&str]) -> bool {
    call.arguments.iter().any(|a| is_keyword(a) && names.contains(&a[0].as_str()))
}

fn no_splat(call: &Call) -> bool {
    !call.arguments.iter().any(|a| is_splat(a))
}

// ---- pytest ----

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

fn too_broad(root: &SyntaxNode, unit: &SourceUnit, callee: &str, broad: &[&str]) -> Vec<Hit> {
    calls_in(root, unit, |at, call, name| {
        name == callee
            && no_splat(call)
            && !keyword_named(call, &["match"])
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

/// `pytest.raises` of a broad exception class without a `match` pattern.
#[must_use]
pub fn pytest_raises_too_broad(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let broad = ["BaseException", "Exception", "ValueError", "OSError", "IOError", "EnvironmentError", "socket.error"];
    too_broad(root, unit, "pytest.raises", &broad)
}

/// `pytest.warns` of a broad warning class without a `match` pattern.
#[must_use]
pub fn pytest_warns_too_broad(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    too_broad(root, unit, "pytest.warns", &["Warning", "UserWarning", "DeprecationWarning"])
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

fn handlers(statement: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    let kids = &statement.children;
    kids.iter()
        .enumerate()
        .filter(|(_, c)| c.kind == "except_clause")
        .filter_map(|(at, clause)| kids.get(at + 2).filter(|b| b.kind == "block").map(|b| (clause, b)))
        .collect()
}

fn bound_name(clause: &SyntaxNode) -> Option<String> {
    let at = clause.children.iter().position(|c| is_token(c, "as"))?;
    clause.children.get(at + 1).map(text)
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

// ---- control flow and exceptions ----

/// The `elif` or `else` after a branch whose last statement is of kind `ender`.
fn else_after(root: &SyntaxNode, ender: &str) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .flat_map(|v| {
            let kids = &v.node.children;
            kids.iter()
                .enumerate()
                .filter(|(_, c)| c.kind == "block")
                .filter_map(|(at, block)| {
                    let next = kids.get(at + 1).filter(|n| is_token(n, "elif") || is_token(n, "else"))?;
                    (body(block).last()?.kind == ender).then(|| Hit::at(next.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// An `else` or `elif` after a branch that returns.
#[must_use]
pub fn superfluous_else_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "return_stmt")
}

/// An `else` or `elif` after a branch that raises.
#[must_use]
pub fn superfluous_else_raise(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "raise_stmt")
}

/// An `else` or `elif` after a branch that breaks.
#[must_use]
pub fn superfluous_else_break(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "break_stmt")
}

/// An `else` or `elif` after a branch that continues.
#[must_use]
pub fn superfluous_else_continue(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    else_after(root, "continue_stmt")
}

fn raises_in<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    for child in &node.children {
        match child.kind.as_str() {
            "raise_stmt" => out.push(child),
            "try_stmt" | "funcdef" | "classdef" | "lambdef" => {}
            _ => raises_in(child, out),
        }
    }
}

/// The builtin classes that catch an instance of the builtin exception `raised`, beyond itself.
fn builtin_bases(raised: &str) -> &'static [&'static str] {
    match raised {
        "KeyError" | "IndexError" => &["LookupError"],
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => &["ArithmeticError"],
        "UnicodeError" | "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => &["ValueError"],
        "NotImplementedError" | "RecursionError" => &["RuntimeError"],
        "FileNotFoundError" | "PermissionError" | "TimeoutError" | "ConnectionError" | "FileExistsError" | "IsADirectoryError" => {
            &["OSError", "IOError", "EnvironmentError"]
        }
        _ => &[],
    }
}

/// The class names an `except` clause lists, or `None` for a bare `except:`.
fn caught_names(clause: &SyntaxNode) -> Option<Vec<String>> {
    let listed: Vec<String> = clause
        .children
        .iter()
        .skip(1)
        .take_while(|c| !is_token(c, "as") && !is_token(c, ":"))
        .flat_map(words)
        .filter(|word| word.starts_with(|c: char| c.is_alphabetic() || c == '_'))
        .collect();
    (!listed.is_empty()).then_some(listed)
}

/// The class a `raise` builds, when it names one (`raise Error(...)` or `raise mod.Error`).
fn raised_class(statement: &SyntaxNode) -> Option<String> {
    let expression = statement.children.get(1)?;
    let head: Vec<String> = words(expression).into_iter().take_while(|w| w != "(").collect();
    head.last().filter(|name| name.starts_with(|c: char| c.is_uppercase())).cloned()
}

/// Whether some handler of the `try` could catch `raised`: a bare or broad handler, one that names the class, or a builtin base.
fn handler_catches(try_statement: &SyntaxNode, raised: &SyntaxNode) -> bool {
    let Some(class) = raised_class(raised) else { return true };
    handlers(try_statement).into_iter().any(|(clause, _)| {
        caught_names(clause).is_none_or(|names| {
            names.iter().any(|name| *name == class || name == "Exception" || name == "BaseException" || builtin_bases(&class).contains(&name.as_str()))
        })
    })
}

/// A `raise` of an exception inside a `try` block whose handlers can catch it.
#[must_use]
pub fn raise_within_try(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|v| v.node.children.iter().any(|c| c.kind == "except_clause"))
        .filter_map(|v| block_of(v.node).map(|block| (v.node, block)))
        .flat_map(|(statement, block)| {
            let mut found = Vec::new();
            raises_in(block, &mut found);
            found
                .into_iter()
                .filter(|r| r.children.len() > 1 && handler_catches(statement, r))
                .map(|r| Hit::at(r.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A `try` whose handlers all only re-raise, so it changes nothing.
#[must_use]
pub fn useless_try_except(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|v| {
            let found = handlers(v.node);
            !found.is_empty()
                && !has_token(v.node, "else")
                && !has_token(v.node, "finally")
                && found.iter().all(|(_, block)| {
                    matches!(body(block).as_slice(), [only] if only.kind == "raise_stmt" && only.children.len() == 1)
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `raise name` of the caught exception, which a bare `raise` writes without the extra frame.
#[must_use]
pub fn verbose_raise(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .flat_map(|v| {
            handlers(v.node)
                .into_iter()
                .filter_map(|(clause, block)| bound_name(clause).map(|name| (name, block)))
                .flat_map(|(name, block)| {
                    let mut found = Vec::new();
                    raises_in(block, &mut found);
                    found
                        .into_iter()
                        .filter(|r| words(r) == ["raise", name.as_str()])
                        .map(|r| Hit::at(r.span))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

// ---- loops and generators ----

fn in_async_function(visit: &Visit<'_>) -> bool {
    visit
        .ancestors
        .iter()
        .rposition(|a| a.kind == "funcdef")
        .is_some_and(|at| at > 0 && visit.ancestors[at - 1].kind == "async_stmt")
}

/// A `for` loop whose only statement yields the loop name, which `yield from` writes.
#[must_use]
pub fn yield_in_for_loop(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["for_stmt"])
        .into_iter()
        .filter(|v| {
            let [_, target, ..] = v.node.children.as_slice() else { return false };
            let name = words(target);
            v.parent().is_none_or(|p| p.kind != "async_stmt")
                && !has_token(v.node, "else")
                && !in_async_function(v)
                && name.len() == 1
                && block_of(v.node).is_some_and(|b| {
                    matches!(body(b).as_slice(), [only] if only.kind == "yield_stmt" && words(only) == ["yield", name[0].as_str()])
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A `yield` in `__init__`, which makes the constructor a generator that returns an object.
#[must_use]
pub fn yield_in_init(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            v.node.children.iter().any(|c| c.kind == "name" && text(c) == "__init__")
                && v.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef")).is_some_and(|a| a.kind == "classdef")
        })
        .flat_map(|v| own_scope(v.node, &["yield_expr"]).into_iter().map(|y| Hit::at(y.span)).collect::<Vec<_>>())
        .collect()
}

/// `while 1:`, which `while True:` states.
#[must_use]
pub fn while_one(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["while_stmt"])
        .into_iter()
        .filter(|v| v.node.children.get(1).is_some_and(|c| words(c) == ["1"]))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

// ---- class bodies and calls ----

fn is_mutable_literal(node: &SyntaxNode) -> bool {
    let atom = unwrap_any(node);
    atom.kind == "atom" && atom.children.first().is_some_and(|c| is_token(c, "[") || is_token(c, "{"))
}

/// A dataclass field whose default is a list, dict or set literal, which Python rejects.
#[must_use]
pub fn mutable_dataclass_default(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|v| {
            v.parent().is_some_and(|d| {
                d.kind == "decorated" && decorator_names(d).iter().any(|n| n.rsplit('.').next() == Some("dataclass"))
            })
        })
        .filter_map(|v| block_of(v.node))
        .flat_map(|block| {
            body(block)
                .into_iter()
                .filter(|s| s.kind == "expr_stmt")
                .filter_map(|s| {
                    let [_, annotated] = s.children.as_slice() else { return None };
                    let [_, annotation, equals, value] = annotated.children.as_slice() else { return None };
                    (annotated.kind == "annassign"
                        && is_token(equals, "=")
                        && !words(annotation).iter().any(|w| w == "ClassVar")
                        && is_mutable_literal(value))
                        .then(|| Hit::at(value.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// `dict.fromkeys(keys, [])`, where every key shares the one mutable value.
#[must_use]
pub fn mutable_fromkeys_value(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| {
            parse_call(v.node).is_some_and(|call| {
                call.path == ["dict", "fromkeys"]
                    && call.arguments.get(1).is_some_and(|a| {
                        matches!(a.first().map(String::as_str), Some("[" | "{"))
                            || ["list", "dict", "set"].iter().any(|w| a == &[(*w).to_owned(), "(".to_owned(), ")".to_owned()])
                    })
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A name assigned twice directly in one class body, where the first value is lost.
#[must_use]
pub fn duplicate_class_field_definition(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter_map(|v| block_of(v.node))
        .flat_map(|block| {
            let mut seen = BTreeSet::new();
            body(block)
                .into_iter()
                .filter(|s| s.kind == "expr_stmt")
                .filter_map(|s| match binding_targets(s).as_slice() {
                    [target] => bare_name(target).filter(|n| !seen.insert(n.clone())).map(|_| Hit::at(s.span)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn operands<'t>(node: &'t SyntaxNode, operator: &str) -> Vec<&'t SyntaxNode> {
    if node.children.len() < 3 {
        return Vec::new();
    }
    node.children.iter().filter(|c| !is_token(c, operator)).collect()
}

/// `isinstance(x, A) or isinstance(x, B)`, which one `isinstance(x, (A, B))` states.
#[must_use]
pub fn duplicate_isinstance_call(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["or_test"])
        .into_iter()
        .filter(|v| {
            let mut seen = BTreeSet::new();
            operands(v.node, "or").into_iter().filter_map(|o| parse_call(unwrap_any(o))).any(|call| {
                call.path == ["isinstance"] && call.arguments.len() == 2 && no_splat(&call) && !seen.insert(call.arguments[0].concat())
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A name listed twice in `__all__`.
#[must_use]
pub fn duplicate_entry_in_dunder_all(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| {
            let [target, operator, value] = v.node.children.as_slice() else { return false };
            let listed = words(value);
            bare_name(target).as_deref() == Some("__all__")
                && matches!(text(operator).as_str(), "=" | "+=")
                && matches!(listed.first().map(String::as_str), Some("[" | "("))
                && split_arguments(&listed).is_some_and(|(entries, _)| {
                    let mut seen = BTreeSet::new();
                    entries.iter().filter(|e| e.len() == 1).any(|e| !seen.insert(e[0].clone()))
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// An `elif` whose body is the same as the branch before it.
#[must_use]
pub fn if_with_same_arms(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .flat_map(|v| {
            let kids = &v.node.children;
            let blocks: Vec<usize> = (0..kids.len()).filter(|&at| kids[at].kind == "block").collect();
            blocks
                .windows(2)
                .filter_map(|pair| {
                    let keyword = kids[..pair[1]].iter().rfind(|c| is_token(c, "elif") || is_token(c, "else"))?;
                    let (before, after) = (words(&kids[pair[0]]), words(&kids[pair[1]]));
                    (is_token(keyword, "elif") && !before.is_empty() && before == after).then(|| Hit::at(keyword.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn has_operand(node: &SyntaxNode, operator: &str, literal: &str) -> bool {
    operands(node, operator).into_iter().any(|o| words(o) == [literal])
}

/// `x and False`, which is always false.
#[must_use]
pub fn expr_and_false(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["and_test"])
        .into_iter()
        .filter(|v| has_operand(v.node, "and", "False"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `x or True`, which is always true.
#[must_use]
pub fn expr_or_true(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["or_test"])
        .into_iter()
        .filter(|v| has_operand(v.node, "or", "True"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn name_and_its_negation(node: &SyntaxNode, operator: &str) -> bool {
    let parts: Vec<Vec<String>> = operands(node, operator).into_iter().map(words).collect();
    parts.iter().any(|name| {
        matches!(name.as_slice(), [only] if is_identifier(only) && !matches!(only.as_str(), "True" | "False" | "None"))
            && parts.iter().any(|other| other.len() == 2 && other[0] == "not" && other[1] == name[0])
    })
}

/// `x and not x`, which is always false.
#[must_use]
pub fn expr_and_not_expr(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["and_test"])
        .into_iter()
        .filter(|v| name_and_its_negation(v.node, "and"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `x or not x`, which is always true.
#[must_use]
pub fn expr_or_not_expr(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["or_test"])
        .into_iter()
        .filter(|v| name_and_its_negation(v.node, "or"))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn is_constant(node: &SyntaxNode) -> bool {
    let leaf = unwrap_any(node);
    matches!(leaf.kind.as_str(), "NUMBER" | "STRING") || matches!(text(leaf).as_str(), "True" | "False" | "None") && leaf.children.is_empty()
}

fn comparisons(root: &SyntaxNode, keep: impl Fn(&[String], &[String], &[String]) -> bool) -> Vec<Hit> {
    of_kinds(root, &["comparison"])
        .into_iter()
        .filter(|v| {
            let [left, operator, right] = v.node.children.as_slice() else { return false };
            keep(&words(left), &words(operator), &words(right))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// A comparison of two literals, whose result is fixed.
#[must_use]
pub fn comparison_of_constant(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["comparison"])
        .into_iter()
        .filter(|v| {
            let [left, operator, right] = v.node.children.as_slice() else { return false };
            matches!(words(operator).join(" ").as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=")
                && is_constant(left)
                && is_constant(right)
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn type_call(tokens: &[String]) -> bool {
    tokens.starts_with(&["type".to_owned(), "(".to_owned()]) && tokens.last().is_some_and(|w| w == ")")
}

/// `type(x) == type(None)`, which `x is None` states.
#[must_use]
pub fn type_none_comparison(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let none = ["type", "(", "None", ")"];
    comparisons(root, |left, operator, right| {
        matches!(operator.join(" ").as_str(), "==" | "!=" | "is" | "is not")
            && type_call(left)
            && type_call(right)
            && (left == none || right == none)
    })
}

/// A membership test against an empty literal, which never holds or always holds.
#[must_use]
pub fn in_empty_collection(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const EMPTY: [&[&str]; 5] = [&["[", "]"], &["(", ")"], &["{", "}"], &["set", "(", ")"], &["frozenset", "(", ")"]];
    comparisons(root, |_, operator, right| {
        matches!(operator.join(" ").as_str(), "in" | "not in") && EMPTY.iter().any(|e| right == *e)
    })
}

/// `sum(lists, [])`, which copies the growing list on each step.
#[must_use]
pub fn quadratic_list_summation(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let empty = ["[".to_owned(), "]".to_owned()];
    calls(root, unit, |call, name| {
        name == "sum"
            && no_splat(call)
            && call.arguments.iter().filter(|a| !is_keyword(a)).nth(1).is_some_and(|a| a == &empty)
    })
}

/// `x = x + 1`, which `x += 1` writes.
#[must_use]
pub fn non_augmented_assignment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const OPERATORS: [&str; 10] = ["+", "-", "*", "/", "//", "%", "**", "<<", ">>", "|"];
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| {
            let [target, equals, value] = v.node.children.as_slice() else { return false };
            let [left, operator, right] = unwrap_any(value).children.as_slice() else { return false };
            is_token(equals, "=")
                && bare_name(target).is_some_and(|n| bare_name(left).as_ref() == Some(&n))
                && OPERATORS.contains(&text(operator).as_str())
                && matches!(unwrap_any(right).kind.as_str(), "NUMBER" | "STRING")
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// An assignment to `self` or `cls` inside a method, which only rebinds the local name.
#[must_use]
pub fn self_or_cls_assignment(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            v.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef")).is_some_and(|a| a.kind == "classdef")
                && !decorated_with(&v.ancestors, "staticmethod")
        })
        .filter_map(|v| {
            let signature = MethodSignature::of(v.node)?;
            let first = (*signature.positional_names().first()?).to_owned();
            matches!(first.as_str(), "self" | "cls").then_some((v.node, first))
        })
        .flat_map(|(function, first)| {
            own_scope(function, &["expr_stmt"])
                .into_iter()
                .flat_map(binding_targets)
                .filter(|t| bare_name(t).as_deref() == Some(first.as_str()))
                .map(|t| Hit::at(t.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A parameter annotated with a plain type whose default is `None`.
#[must_use]
pub fn implicit_optional(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    const PLAIN: [&str; 21] = [
        "int", "str", "float", "bool", "bytes", "complex", "list", "dict", "set", "tuple", "frozenset", "List", "Dict",
        "Set", "Tuple", "FrozenSet", "Sequence", "Mapping", "Iterable", "Callable", "Type",
    ];
    of_kinds(root, &["typedargslist"])
        .into_iter()
        .flat_map(|v| {
            let kids = &v.node.children;
            (0..kids.len().saturating_sub(2))
                .filter(|&at| kids[at].kind == "tfpdef" && is_token(&kids[at + 1], "=") && words(&kids[at + 2]) == ["None"])
                .filter(|&at| {
                    let annotation: Vec<String> = kids[at].children.iter().skip(2).flat_map(words).collect();
                    annotation.first().is_some_and(|w| PLAIN.contains(&w.as_str()))
                        && !annotation.iter().any(|w| matches!(w.as_str(), "None" | "Optional" | "Any" | "object"))
                })
                .map(|at| Hit::at(kids[at].span))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn is_placeholder(statement: &SyntaxNode) -> bool {
    let all = words(statement);
    statement.kind == "pass_stmt"
        || all == ["..."]
        || (statement.kind == "expr_stmt" && all.len() == 1 && unwrap_any(statement).kind == "STRING")
}

/// A `@property` that has statements but never returns, yields or raises, so it gives `None`.
#[must_use]
pub fn property_without_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            decorated_with(&v.ancestors, "property")
                && !decorated_with(&v.ancestors, "abstractmethod")
                && block_of(v.node).is_some_and(|b| body(b).iter().any(|s| !is_placeholder(s)))
                && own_scope(v.node, &["return_stmt", "yield_expr", "raise_stmt"]).is_empty()
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}
