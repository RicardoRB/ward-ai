//! Statements after a jump, and functions that return a value on some paths only.
use super::bodies::own_scope;
use super::helpers::{binding_targets, binding_value, is_token, of_kinds};
use super::scope_checks::own_methods;
use super::scope_names::FileNames;
use crate::domain::flow::{Aliases, import_aliases};
use crate::domain::syntax::unwrap;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use ward_analysis_engine::domain::check::{leaves, text};

const SEQUENCES: &[&str] = &["file_input", "block", "stmt", "simple_stmts"];
const WRAPPERS: &[&str] = &[
    "simple_stmt",
    "small_stmt",
    "flow_stmt",
    "import_stmt",
    "compound_stmt",
    "async_stmt",
];
const SCOPES: &[&str] = &["funcdef", "classdef", "lambdef", "lambdef_nocond"];
// `abort` is the Flask and Werkzeug helper that always raises an HTTP exception.
const EXIT_CALLS: &[&str] =
    &["sys.exit", "os._exit", "exit", "quit", "abort", "flask.abort"];
const CALL_HEAD_TOKENS: usize = 6;

/// The statements of a node, seen through the wrapper nodes of the grammar.
#[must_use]
pub fn statement_leaves(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

fn collect<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    let parts: Vec<&SyntaxNode> = node
        .children
        .iter()
        .filter(|c| !c.children.is_empty())
        .collect();
    if SEQUENCES.contains(&node.kind.as_str()) {
        for part in parts {
            collect(part, found);
        }
    } else if WRAPPERS.contains(&node.kind.as_str()) && parts.len() == 1 {
        collect(parts[0], found);
    } else {
        found.push(node);
    }
}

// ---- unreachable-statement ----

fn next_reported(statements: &[&SyntaxNode], next: usize) -> usize {
    if next < statements.len() && statements[next].kind == "yield_stmt" {
        return (next + 1).min(statements.len());
    }
    next
}

fn after_jumps(statements: &[&SyntaxNode], found: &mut Vec<Hit>) {
    for (at, statement) in statements.iter().enumerate() {
        let jump = matches!(
            statement.kind.as_str(),
            "return_stmt" | "raise_stmt" | "break_stmt" | "continue_stmt"
        );
        let next = next_reported(statements, at + 1);
        if jump && next < statements.len() {
            found.push(Hit::at(statements[next].span));
        }
    }
}

/// A statement right after a `return`, `raise`, `break` or `continue`.
#[must_use]
pub fn unreachable_statement(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["file_input", "block"]) {
        after_jumps(&statement_leaves(visit.node), &mut found);
    }
    found
}

// ---- inconsistent-return-statements ----

fn children_of<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

fn has_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| is_token(c, word))
}

fn is_scope(node: &SyntaxNode) -> bool {
    SCOPES.contains(&node.kind.as_str())
}

fn only_text(node: &SyntaxNode) -> String {
    let tokens = leaves(node);
    if tokens.len() == 1 {
        text(tokens[0])
    } else {
        String::new()
    }
}

fn has_break(node: &SyntaxNode) -> bool {
    if is_scope(node) || matches!(node.kind.as_str(), "for_stmt" | "while_stmt") {
        return false;
    }
    node.kind == "break_stmt" || node.children.iter().any(has_break)
}

fn while_ends(node: &SyntaxNode, calls: &Calls) -> bool {
    let condition = node.children.iter().find(|c| c.kind == "namedexpr_test");
    let blocks = children_of(node, "block");
    let always_true = condition.is_some_and(|c| matches!(only_text(c).as_str(), "True" | "1"));
    let exits_early = blocks.first().is_some_and(|b| has_break(b));
    let else_ends = blocks.get(1).is_some_and(|b| ends_in_return(b, calls));
    (always_true && !exits_early) || else_ends
}

/// The calls that never return: the known ones and those that the file declares.
type Calls = BTreeSet<String>;

fn ends_in_return(block: &SyntaxNode, calls: &Calls) -> bool {
    any_ends(&statement_leaves(block), false, calls)
}

fn any_ends(statements: &[&SyntaxNode], return_after: bool, calls: &Calls) -> bool {
    statements.iter().enumerate().any(|(at, statement)| {
        let later = return_after || statements[at + 1..].iter().any(|s| s.kind == "return_stmt");
        ends(statement, later, calls)
    })
}

fn ends(node: &SyntaxNode, return_after: bool, calls: &Calls) -> bool {
    if is_scope(node) {
        return false;
    }
    match node.kind.as_str() {
        "return_stmt" | "raise_stmt" => true,
        "assert_stmt" => asserts_false(node),
        "if_stmt" => if_ends(node, return_after, calls),
        "while_stmt" => while_ends(node, calls),
        "try_stmt" => try_ends(node, calls),
        _ => calls_exit(node, calls) || node.children.iter().any(|c| ends(c, false, calls)),
    }
}

fn asserts_false(node: &SyntaxNode) -> bool {
    let tokens = leaves(node);
    tokens.len() > 1 && matches!(text(tokens[1]).as_str(), "False" | "0")
}

fn if_ends(node: &SyntaxNode, return_after: bool, calls: &Calls) -> bool {
    let blocks = children_of(node, "block");
    if has_token(node, "else") {
        blocks.iter().all(|b| ends_in_return(b, calls))
    } else {
        return_after && blocks.iter().any(|b| ends_in_return(b, calls))
    }
}

fn try_ends(node: &SyntaxNode, calls: &Calls) -> bool {
    let handlers = children_of(node, "except_clause").len();
    let blocks = children_of(node, "block");
    let body_ends = blocks.first().is_some_and(|b| ends_in_return(b, calls));
    // The `else` block runs when the body completes, so it ends the try like the body does.
    let else_ends = has_token(node, "else")
        && blocks
            .get(handlers + 1)
            .is_some_and(|b| ends_in_return(b, calls));
    let handler_blocks: Vec<&&SyntaxNode> = blocks.iter().skip(1).take(handlers).collect();
    // a `try` with only a `finally` has no handler to leave the body early
    (body_ends || else_ends)
        && handler_blocks.len() == handlers
        && handler_blocks.iter().all(|b| ends_in_return(b, calls))
}

fn calls_exit(node: &SyntaxNode, calls: &Calls) -> bool {
    let head: String = leaves(node)
        .into_iter()
        .take(CALL_HEAD_TOKENS)
        .map(text)
        .collect();
    let known = EXIT_CALLS.iter().copied().chain(calls.iter().map(String::as_str));
    known.into_iter().any(|call| head.starts_with(&format!("{call}(")))
}

fn collect_returns<'t>(node: &'t SyntaxNode, returns: &mut Vec<&'t SyntaxNode>) {
    if is_scope(node) {
        return;
    }
    if node.kind == "return_stmt" {
        returns.push(node);
    }
    for child in &node.children {
        collect_returns(child, returns);
    }
}

/// `never` names the calls of the function that never return. It is asked only when the answer
/// depends on it: the function returns a value everywhere it returns, and no written statement
/// ends each path.
fn inconsistent(function: &SyntaxNode, never: impl FnOnce() -> Calls) -> bool {
    let Some(body) = function.children.iter().find(|c| c.kind == "block") else {
        return false;
    };
    let mut returns = Vec::new();
    collect_returns(body, &mut returns);
    let explicit = returns
        .iter()
        .filter(|r| r.children.iter().any(|c| !c.children.is_empty()))
        .count();
    if explicit == 0 || explicit != returns.len() {
        return explicit != 0;
    }
    !ends_in_return(body, &Calls::new()) && !ends_in_return(body, &never())
}

/// What the calls of a file mean, to tell which never return.
struct Exits<'t> {
    file: FileNames<'t>,
    /// Whether a field of a class holds an argument parser, by class and field.
    parsers: RefCell<HashMap<(usize, String), bool>>,
    aliases: Aliases,
}

const PARSER: &str = "argparse.ArgumentParser";
const ASSERT_NEVER: [&str; 2] = ["typing.assert_never", "typing_extensions.assert_never"];
/// Whether a method of the class assigns the attribute as one of several targets.
fn unpacks_field<'t>(file: &FileNames<'t>, class: &'t SyntaxNode, written: &[String; 2]) -> bool {
    file.lineage(class).iter().any(|one| {
        of_kinds(one, &["expr_stmt"]).into_iter().any(|visit| {
            binding_targets(visit.node).into_iter().any(|target| {
                let listed = text(target);
                listed.contains(',') && listed.split([',', '(', ')', '[', ']', '*']).any(|one| written.iter().any(|w| w == one))
            })
        })
    })
}

/// The methods of an argument parser that end the process.
const PARSER_EXITS: [&str; 2] = ["error", "exit"];

impl<'t> Exits<'t> {
    /// The calls written in the function that never return.
    fn calls(&self, function: &'t SyntaxNode, ancestors: &[&'t SyntaxNode]) -> Calls {
        let mut chain = ancestors.to_vec();
        chain.push(function);
        own_scope(function, &["atom_expr"])
            .into_iter()
            .filter_map(|call| {
                let written = text(call);
                let head = written.split_once('(')?.0;
                head.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.').then(|| head.to_owned())
            })
            .filter(|head| self.never(&chain, head))
            .collect()
    }

    fn never(&self, chain: &[&'t SyntaxNode], head: &str) -> bool {
        let parts: Vec<&str> = head.split('.').collect();
        let class = chain.iter().rev().find(|a| a.kind == "classdef").copied();
        match parts.as_slice() {
            [name] => self.bare(chain, name),
            ["self" | "cls", method] => class.is_some_and(|class| self.method(class, method)),
            ["self" | "cls", field, method] => {
                PARSER_EXITS.contains(method) && class.is_some_and(|class| self.parser_field(class, field))
            }
            [owner, method] => self.member(chain, owner, method),
            _ => false,
        }
    }

    fn resolved(&self, written: &str) -> String {
        let (first, rest) = written.split_once('.').map_or((written, None), |(a, b)| (a, Some(b)));
        let target = self.aliases.get(first).map_or(first, String::as_str);
        rest.map_or_else(|| target.to_owned(), |rest| format!("{target}.{rest}"))
    }

    fn bare(&self, chain: &[&'t SyntaxNode], name: &str) -> bool {
        self.file.lookup(chain, name).is_some_and(|(_, names)| {
            let only_functions = !names.bound.binds() && names.classes.is_empty();
            match names.functions.as_slice() {
                [] => only_functions && self.file.means(chain, name, &ASSERT_NEVER),
                functions => only_functions && functions.iter().all(|f| never_returns(f)),
            }
        })
    }

    /// `owner.method(...)`, the owner a class of the file, an argument parser or a module.
    fn member(&self, chain: &[&'t SyntaxNode], owner: &str, method: &str) -> bool {
        self.file.lookup(chain, owner).is_some_and(|(_, names)| {
            if let Some(class) = names.classes.last() {
                return self.method(class, method);
            }
            if names.imported {
                return self.file.means(chain, &format!("{owner}.{method}"), &ASSERT_NEVER);
            }
            let bound = &names.bound;
            PARSER_EXITS.contains(&method)
                && bound.parameter.is_none()
                && !bound.other
                && bound.unpacked.is_empty()
                && !bound.values.is_empty()
                && bound.values.iter().all(|value| self.builds_parser(value) || self.builds_subparser(chain, value))
        })
    }

    /// Whether the nearest class that has the method, the class itself first, says that it never
    /// returns.
    fn method(&self, class: &'t SyntaxNode, name: &str) -> bool {
        self.file
            .lineage(class)
            .iter()
            .map(|one| own_methods(one, name))
            .find(|methods| !methods.is_empty())
            .is_some_and(|methods| methods.iter().all(|f| never_returns(f)))
    }

    /// Whether every assignment of `self.field` in the class builds an argument parser.
    fn parser_field(&self, class: &'t SyntaxNode, field: &str) -> bool {
        let at = (std::ptr::from_ref(class).addr(), field.to_owned());
        if let Some(found) = self.parsers.borrow().get(&at) {
            return *found;
        }
        let written = [format!("self.{field}"), format!("cls.{field}")];
        let values: Vec<&SyntaxNode> = self
            .file
            .lineage(class)
            .iter()
            .flat_map(|one| {
                of_kinds(one, &["expr_stmt"])
                    .into_iter()
                    .map(|visit| visit.node)
                    .filter(|statement| {
                        binding_targets(statement).into_iter().any(|target| written.contains(&text(target)))
                    })
                    .chain(class_attribute(one, field))
            })
            .map(binding_value)
            .collect();
        let found = !unpacks_field(&self.file, class, &written) && !values.is_empty() && values.into_iter().all(|value| self.builds_parser(value));
        self.parsers.borrow_mut().insert(at, found);
        found
    }

    /// `name.add_parser(...)`, each `name` being what `add_subparsers` of an argument parser
    /// gives.
    fn builds_subparser(&self, chain: &[&'t SyntaxNode], value: &SyntaxNode) -> bool {
        let written = text(unwrap(value));
        let Some((commands, _)) = written.split_once(".add_parser(") else {
            return false;
        };
        self.bound_values(chain, commands).is_some_and(|values| {
            values.iter().all(|value| {
                let written = text(unwrap(value));
                let parser = written.split_once(".add_subparsers(").map(|(parser, _)| parser.to_owned());
                parser
                    .and_then(|parser| self.bound_values(chain, &parser))
                    .is_some_and(|parsers| parsers.iter().all(|one| self.builds_parser(one)))
            })
        })
    }

    /// What is assigned to `name`, when assignments are all that bind it.
    fn bound_values(&self, chain: &[&'t SyntaxNode], name: &str) -> Option<Vec<&'t SyntaxNode>> {
        let (_, names) = self.file.lookup(chain, name)?;
        let bound = &names.bound;
        let assigned = bound.parameter.is_none() && !bound.other && bound.unpacked.is_empty() && !bound.values.is_empty();
        assigned.then(|| bound.values.clone())
    }

    fn builds_parser(&self, value: &SyntaxNode) -> bool {
        let value = unwrap(value);
        let Some(call) = value.children.last() else {
            return false;
        };
        let (written, arguments) = (text(value), text(call));
        let head = written.strip_suffix(&arguments).unwrap_or_default();
        arguments.starts_with('(') && self.resolved(head) == PARSER
    }
}

/// The statements of the class body that assign the attribute.
fn class_attribute<'t>(class: &'t SyntaxNode, name: &str) -> impl Iterator<Item = &'t SyntaxNode> {
    class
        .children
        .iter()
        .filter(|child| child.kind == "block")
        .flat_map(statement_leaves)
        .filter(move |statement| {
            statement.kind == "expr_stmt" && binding_targets(statement).into_iter().any(|target| text(target) == name)
        })
}

fn never_returns(function: &SyntaxNode) -> bool {
    let pairs = function.children.windows(2);
    let mut returned = pairs.filter(|pair| text(&pair[0]) == "->").map(|pair| text(&pair[1]));
    returned.any(|written| {
        let name = written.trim_matches(['"', '\'']).rsplit('.').next().unwrap_or_default();
        matches!(name, "NoReturn" | "Never")
    })
}

/// A function that returns a value on some paths and falls off the end on others.
#[must_use]
pub fn inconsistent_return_statements(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let exits = Exits { file: FileNames::new(root), parsers: RefCell::default(), aliases: import_aliases(root, Some(unit.path())) };
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| inconsistent(v.node, || exits.calls(v.node, &v.ancestors)))
        .map(|v| Hit::at(v.node.span))
        .collect()
}
