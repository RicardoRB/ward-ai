//! Unused parameters, unused private typing names, reassigned parameters, repeated string literals,
//! unannotated dataclass fields, async functions that never await and other checks of one definition.
use crate::domain::syntax::{ASSIGNMENT_PARTS, DUNDER_MARKERS_LEN};
use super::bodies::{child, own, own_scope, parameter_names};
use super::class_index::bases_of;
use super::docstring::{docstring, docstrings};
use super::resolved_calls::Names;
use super::helpers::{bare_name, binding_targets, decorator_names, of_kinds, unwrap_any};
use super::shapes::{class_head, statements};
use super::support::{FindBoxed, Hit};
use crate::domain::syntax::is_identifier;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The fewest characters between the quotes for a literal to count as repeated.
const MIN_LITERAL_CHARS: usize = 3;

// ---- readers ----

fn core(statement: &SyntaxNode) -> &SyntaxNode {
    let node = unwrap_any(statement);
    match node.children.first() {
        Some(first) if node.kind == "simple_stmts" => unwrap_any(first),
        _ => node,
    }
}

fn last_segment(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

fn is_dunder(name: &str) -> bool {
    name.len() > DUNDER_MARKERS_LEN && name.starts_with("__") && name.ends_with("__")
}

/// What surrounds a definition: its decorators, whether it is async, the scope that holds it.
struct Context<'t> {
    decorators: Vec<String>,
    is_async: bool,
    owner: Option<&'t SyntaxNode>,
}

fn context<'t>(ancestors: &[&'t SyntaxNode]) -> Context<'t> {
    let mut found = Context { decorators: Vec::new(), is_async: false, owner: None };
    let mut rest = ancestors.iter().rev().peekable();
    while let Some(node) = rest.peek() {
        match node.kind.as_str() {
            "async_stmt" => found.is_async = true,
            "decorated" => found.decorators.extend(decorator_names(node)),
            "stmt" | "compound_stmt" => {}
            _ => break,
        }
        rest.next();
    }
    found.owner = rest.find(|n| n.kind == "funcdef" || n.kind == "classdef").copied();
    found
}

/// Whether a class lists a base other than `object`.
fn has_real_bases(class: &SyntaxNode) -> bool {
    // The bases are before the body, and each method of the class asks for them.
    bases_of(&class_head(class)).iter().any(|base| base != "object")
}

fn plain_decorators(decorators: &[String]) -> bool {
    decorators.iter().all(|d| {
        matches!(last_segment(d), "staticmethod" | "classmethod" | "property" | "setter" | "getter" | "deleter")
    })
}

fn word_runs(source: &str) -> impl Iterator<Item = &str> {
    source.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty())
}

fn is_f_string(token: &str) -> bool {
    token.chars().take_while(|c| c.is_ascii_alphabetic()).any(|c| c == 'f' || c == 'F')
}

/// The names a subtree reads: its tokens and the words of its f-strings.
fn words(node: &SyntaxNode) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for leaf in leaves(node) {
        let token = text(leaf);
        if leaf.kind == "STRING" && is_f_string(&token) {
            found.extend(word_runs(&token).map(str::to_owned));
        }
        found.insert(token);
    }
    found
}

fn trivial_statement(statement: &SyntaxNode) -> bool {
    let node = core(statement);
    let source = text(node);
    source == "pass"
        || source == "..."
        || node.kind == "STRING"
        || (node.kind == "raise_stmt" && source.contains("NotImplementedError"))
}

fn trivial_body(function: &SyntaxNode) -> bool {
    child(function, "block").is_none_or(|block| statements(block).into_iter().all(trivial_statement))
}

/// The parameter names of a function with the node that spells each.
fn parameters(function: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    let Some(list) = child(function, "parameters") else { return Vec::new() };
    own(list, &["tfpdef"], &[])
        .into_iter()
        .filter_map(|p| leaves(p).first().map(|name| (text(name), *name)))
        .collect()
}

fn name_span(function: &SyntaxNode) -> ward_analysis_api::domain::ir::Span {
    child(function, "name").map_or(function.span, |n| n.span)
}

// ---- unused parameters ----

#[derive(PartialEq, Eq, Clone, Copy)]
enum Kind {
    Function,
    Method,
    ClassMethod,
    StaticMethod,
}

fn kind_of(function: &SyntaxNode, context: &Context<'_>) -> Option<Kind> {
    if !plain_decorators(&context.decorators) {
        return None;
    }
    let Some(owner) = context.owner.filter(|o| o.kind == "classdef") else { return Some(Kind::Function) };
    let name = child(function, "name").map(text).unwrap_or_default();
    if is_dunder(&name) || has_real_bases(owner) {
        return None;
    }
    let has = |word: &str| context.decorators.iter().any(|d| last_segment(d) == word);
    Some(if has("staticmethod") {
        Kind::StaticMethod
    } else if has("classmethod") {
        Kind::ClassMethod
    } else {
        Kind::Method
    })
}

fn unused_parameters(root: &SyntaxNode, wanted: Kind) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let context = context(&visit.ancestors);
        if kind_of(visit.node, &context) != Some(wanted) || trivial_body(visit.node) {
            continue;
        }
        let used = child(visit.node, "block").map(words).unwrap_or_default();
        if used.contains("locals") || used.contains("vars") {
            continue;
        }
        let skip = usize::from(matches!(wanted, Kind::Method | Kind::ClassMethod));
        found.extend(
            parameters(visit.node)
                .into_iter()
                .skip(skip)
                .filter(|(name, _)| !name.starts_with('_') && !used.contains(name))
                .map(|(_, node)| Hit::at(node.span)),
        );
    }
    found
}

fn unused_lambda_parameters(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["lambdef"]) {
        let Some(body) = visit.node.children.last() else { continue };
        let used = words(body);
        found.extend(
            own(visit.node, &["vfpdef"], &["lambdef"])
                .into_iter()
                .filter_map(|p| leaves(p).first().copied())
                .filter(|name| {
                    let word = text(name);
                    !word.starts_with('_') && !used.contains(&word)
                })
                .map(|name| Hit::at(name.span)),
        );
    }
    found
}

// ---- parameter assignment ----

fn assigned_targets(statement: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut targets = binding_targets(statement);
    if statement.children.get(1).is_some_and(|op| op.kind == "augassign") {
        targets.push(&statement.children[0]);
    }
    targets
}

fn parameter_assignment(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let names: BTreeSet<String> = parameters(visit.node).into_iter().map(|(n, _)| n).collect();
        for statement in own_scope(visit.node, &["expr_stmt"]) {
            found.extend(
                assigned_targets(statement)
                    .into_iter()
                    .filter(|t| bare_name(t).is_some_and(|n| names.contains(&n) && !n.starts_with('_')))
                    .map(|t| Hit::at(t.span)),
            );
        }
    }
    found
}

// ---- repeated string literals ----

const REPEATS: usize = 4;

fn plain_string(token: &str) -> Option<String> {
    let prefix: String = token.chars().take_while(char::is_ascii_alphabetic).collect();
    if prefix.chars().any(|c| matches!(c, 'f' | 'F' | 'b' | 'B')) {
        return None;
    }
    let inner = token[prefix.len()..].trim_matches(['"', '\'']);
    (inner.chars().count() >= MIN_LITERAL_CHARS).then(|| token.to_owned())
}

/// The start offsets of the string literals inside a `Literal[...]` subscript, where `Literal` is
/// the name that the file's imports resolve to `typing.Literal` or `typing_extensions.Literal`
/// (`import typing as t` then `t.Literal`, `from typing import Literal as L` then `L`).
fn literal_subscript_strings(root: &SyntaxNode, unit: &SourceUnit) -> BTreeSet<usize> {
    let names = Names::of(root, unit);
    let mut inside = BTreeSet::new();
    for visit in of_kinds(root, &["atom_expr"]) {
        let parts = &visit.node.children;
        let Some(open) = parts.iter().position(|part| leaves(part).first().is_some_and(|l| text(l) == "[")) else {
            continue;
        };
        let head: Vec<String> = parts[..open].iter().flat_map(|part| leaves(part)).map(text).filter(|w| w != ".").collect();
        if head.is_empty() || !head.iter().all(|word| is_identifier(word)) {
            continue;
        }
        let literal = names.resolve(&head).is_some_and(|name| matches!(name.as_str(), "typing.Literal" | "typing_extensions.Literal" | "Literal"));
        if literal {
            inside.extend(leaves(&parts[open]).into_iter().filter(|l| l.kind == "STRING").map(|l| l.span.start_offset()));
        }
    }
    inside
}

fn multiple_string_literals(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let documented: BTreeSet<usize> = docstrings(root).iter().map(|d| d.span.start_offset()).collect();
    let in_literal = literal_subscript_strings(root, unit);
    let mut seen: BTreeMap<String, (usize, ward_analysis_api::domain::ir::Span)> = BTreeMap::new();
    for leaf in leaves(root).into_iter().filter(|l| l.kind == "STRING") {
        if documented.contains(&leaf.span.start_offset()) || in_literal.contains(&leaf.span.start_offset()) {
            continue;
        }
        if let Some(token) = plain_string(&text(leaf)) {
            seen.entry(token).or_insert((0, leaf.span)).0 += 1;
        }
    }
    seen.into_iter()
        .filter(|(_, (count, _))| *count >= REPEATS)
        .map(|(token, (count, span))| Hit::with(span, format!("{token} appears {count} times")))
        .collect()
}

// ---- dataclasses ----

fn imports_module(root: &SyntaxNode, module: &str) -> bool {
    of_kinds(root, &["import_name", "import_from"]).iter().any(|v| {
        leaves(v.node).iter().any(|l| l.kind == "NAME" && text(l) == module)
    })
}

fn implicit_class_var_in_dataclass(root: &SyntaxNode) -> Vec<Hit> {
    if !imports_module(root, "dataclasses") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for visit in of_kinds(root, &["classdef"]) {
        let context = context(&visit.ancestors);
        if !context.decorators.iter().any(|d| last_segment(d) == "dataclass") {
            continue;
        }
        let Some(block) = child(visit.node, "block") else { continue };
        for statement in statements(block) {
            let node = core(statement);
            if node.kind != "expr_stmt" || node.children.len() != ASSIGNMENT_PARTS || text(&node.children[1]) != "=" {
                continue;
            }
            if bare_name(&node.children[0]).is_some_and(|n| !is_dunder(&n)) {
                found.push(Hit::at(node.children[0].span));
            }
        }
    }
    found
}

// ---- async ----

fn own_words(node: &SyntaxNode, found: &mut BTreeSet<String>) {
    for part in &node.children {
        if part.kind == "funcdef" || part.kind == "classdef" {
            continue;
        }
        if part.children.is_empty() {
            found.insert(text(part));
        } else {
            own_words(part, found);
        }
    }
}

fn unused_async(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let context = context(&visit.ancestors);
        if !context.is_async || !context.decorators.is_empty() || trivial_body(visit.node) {
            continue;
        }
        let name = child(visit.node, "name").map(text).unwrap_or_default();
        if is_dunder(&name) || context.owner.is_some_and(|o| o.kind == "classdef" && has_real_bases(o)) {
            continue;
        }
        let mut seen = BTreeSet::new();
        if let Some(block) = child(visit.node, "block") {
            own_words(block, &mut seen);
        }
        if !["await", "async", "yield"].iter().any(|w| seen.contains(*w)) {
            found.push(Hit::at(name_span(visit.node)));
        }
    }
    found
}

fn cancel_scope_no_checkpoint(root: &SyntaxNode) -> Vec<Hit> {
    const SCOPES: [&str; 5] = ["fail_after", "fail_at", "move_on_after", "move_on_at", "CancelScope"];
    if !imports_module(root, "trio") && !imports_module(root, "anyio") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for visit in of_kinds(root, &["with_stmt"]) {
        if visit.ancestors.last().is_some_and(|p| p.kind == "async_stmt") {
            continue;
        }
        let scoped = visit.node.children.iter().filter(|c| c.kind == "with_item").any(|item| {
            let source = text(item);
            ["trio", "anyio"].iter().any(|m| {
                SCOPES.iter().any(|s| source.starts_with(&format!("{m}.{s}(")))
            })
        });
        let Some(block) = child(visit.node, "block") else { continue };
        let mut seen = BTreeSet::new();
        own_words(block, &mut seen);
        if scoped && !["await", "async"].iter().any(|w| seen.contains(*w)) {
            found.push(Hit::at(visit.node.span));
        }
    }
    found
}

// ---- classes ----

fn no_self_use(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let context = context(&visit.ancestors);
        let Some(owner) = context.owner.filter(|o| o.kind == "classdef") else { continue };
        let name = child(visit.node, "name").map(text).unwrap_or_default();
        let lowered = name.to_lowercase();
        if !context.decorators.is_empty()
            || has_real_bases(owner)
            || is_dunder(&name)
            || lowered.starts_with("test")
            || lowered.starts_with("setup")
            || lowered.starts_with("teardown")
            || trivial_body(visit.node)
        {
            continue;
        }
        let first = parameters(visit.node).into_iter().next().map(|(n, _)| n);
        let used = child(visit.node, "block").map(words).unwrap_or_default();
        let blind = used.contains("locals") || used.contains("vars") || used.contains("__class__") || used.contains("super");
        if first.as_deref() == Some("self") && !used.contains("self") && !blind {
            found.push(Hit::at(name_span(visit.node)));
        }
    }
    found
}

fn init_assignment(statement: &SyntaxNode, names: &BTreeSet<String>) -> bool {
    let node = core(statement);
    if node.kind != "expr_stmt" || node.children.len() != ASSIGNMENT_PARTS || text(&node.children[1]) != "=" {
        return false;
    }
    let target = text(&node.children[0]);
    let value = text(&node.children[2]);
    target.strip_prefix("self.").is_some_and(|n| n == value && !n.contains('.')) && names.contains(&value)
}

fn class_as_data_structure(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["classdef"]) {
        let context = context(&visit.ancestors);
        if !context.decorators.is_empty() || has_real_bases(visit.node) {
            continue;
        }
        let Some(block) = child(visit.node, "block") else { continue };
        let members: Vec<&SyntaxNode> =
            statements(block).into_iter().map(core).filter(|n| n.kind != "STRING").collect();
        let [init] = members.as_slice() else { continue };
        if init.kind != "funcdef" || child(init, "name").map(text).as_deref() != Some("__init__") {
            continue;
        }
        let names: BTreeSet<String> = parameters(init).into_iter().skip(1).map(|(n, _)| n).collect();
        let Some(inner) = child(init, "block") else { continue };
        let body: Vec<&SyntaxNode> = statements(inner).into_iter().filter(|s| !trivial_statement(s)).collect();
        if body.len() >= 2 && body.iter().all(|s| init_assignment(s, &names)) {
            found.push(Hit::at(name_span(visit.node)));
        }
    }
    found
}

// ---- tests, overloads and conditions ----

fn pytest_fixture_param_without_value(root: &SyntaxNode) -> Vec<Hit> {
    if !imports_module(root, "pytest") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let name = child(visit.node, "name").map(text).unwrap_or_default();
        let Some(list) = child(visit.node, "parameters").and_then(|p| child(p, "typedargslist")) else { continue };
        if !name.starts_with("test") {
            continue;
        }
        for (index, part) in list.children.iter().enumerate() {
            let defaulted = list.children.get(index + 1).is_some_and(|next| text(next) == "=");
            let Some(word) = leaves(part).first().map(|l| text(l)).filter(|_| part.kind == "tfpdef") else { continue };
            if !defaulted && word.starts_with('_') && !word.starts_with("__") && word.len() > 1 {
                found.push(Hit::at(leaves(part)[0].span));
            }
        }
    }
    found
}

fn overload_with_docstring(root: &SyntaxNode) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| context(&v.ancestors).decorators.iter().any(|d| last_segment(d) == "overload"))
        .filter_map(|v| docstring(v.node))
        .map(|doc| Hit::at(doc.span))
        .collect()
}

fn pure_condition(condition: &SyntaxNode) -> bool {
    leaves(condition).iter().all(|l| !matches!(text(l).as_str(), "(" | "[" | ":=" | "await" | "yield" | "lambda"))
}

fn unnecessary_if(root: &SyntaxNode) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .map(|v| v.node)
        .filter(|node| {
            let [_, condition, _, block] = node.children.as_slice() else { return false };
            let only_pass = statements(block).iter().all(|s| text(core(s)) == "pass");
            block.kind == "block" && only_pass && pure_condition(condition)
        })
        .map(|node| Hit::at(node.span))
        .collect()
}

fn used_dummy_variable(root: &SyntaxNode) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["funcdef"]) {
        let mut mentions: BTreeMap<String, usize> = BTreeMap::new();
        for node in own(visit.node, &["NAME"], &["funcdef", "classdef"]) {
            *mentions.entry(text(node)).or_default() += 1;
        }
        let mut reported = BTreeSet::new();
        // A name declared `global` or `nonlocal` is a variable of the module or of the outer function, not a local dummy.
        let mut outside: BTreeSet<String> =
            own_scope(visit.node, &["global_stmt", "nonlocal_stmt"]).into_iter().flat_map(|declaration| leaves(declaration).into_iter().map(text)).collect();
        // A parameter named with an underscore is part of the signature, so it cannot be renamed as a local dummy.
        outside.extend(parameter_names(visit.node));
        for statement in own_scope(visit.node, &["expr_stmt"]) {
            for target in assigned_targets(statement) {
                let Some(name) = bare_name(target) else { continue };
                let dummy = name.starts_with('_') && !name.starts_with("__") && name.len() > 1 && !outside.contains(&name);
                if dummy && mentions.get(&name).is_some_and(|n| *n >= 2) && reported.insert(name) {
                    found.push(Hit::at(target.span));
                }
            }
        }
    }
    found
}

// ---- private typing names ----

fn private_definitions<'t>(root: &'t SyntaxNode, kind: &str) -> Vec<(String, &'t SyntaxNode)> {
    let mut found = Vec::new();
    for statement in root.children.iter().filter(|c| c.kind == "stmt").map(core) {
        let (name, matched) = match (kind, statement.kind.as_str()) {
            ("type-var", "expr_stmt") => {
                let value = text(statement.children.last().unwrap_or(statement));
                let call = ["TypeVar(", "typing.TypeVar(", "ParamSpec(", "typing.ParamSpec(", "TypeVarTuple(", "typing.TypeVarTuple("];
                (bare_name(&statement.children[0]), statement.children.len() == ASSIGNMENT_PARTS && call.iter().any(|c| value.starts_with(c)))
            }
            ("type-alias", "expr_stmt") => {
                let annotation = statement.children.get(1).filter(|a| a.kind == "annassign").map(|a| text(&a.children[1]));
                (bare_name(&statement.children[0]), annotation.is_some_and(|a| last_segment(&a) == "TypeAlias"))
            }
            ("protocol" | "typed-dict", "classdef") => {
                let base = if kind == "protocol" { "Protocol" } else { "TypedDict" };
                let listed = child(statement, "arglist").map(text).unwrap_or_default();
                (child(statement, "name").map(text), listed.split(',').any(|b| last_segment(b.split('[').next().unwrap_or(b)) == base))
            }
            _ => (None, false),
        };
        if let Some(name) = name.filter(|n| matched && n.starts_with('_') && !is_dunder(n)) {
            found.push((name, statement));
        }
    }
    found
}

fn unused_private(root: &SyntaxNode, kind: &str) -> Vec<Hit> {
    let all = leaves(root);
    private_definitions(root, kind)
        .into_iter()
        .filter(|(name, node)| {
            // The definition itself does not use the name: not its own token, and for a type variable
            // or an alias not the string that spells it.
            let own = child(node, "name").map(|n| n.span.start_offset());
            let inside = |l: &SyntaxNode| {
                own == Some(l.span.start_offset())
                    || (own.is_none() && (node.span.start_offset()..node.span.end_offset()).contains(&l.span.start_offset()))
            };
            !all.iter().any(|l| {
                !inside(l)
                    && match l.kind.as_str() {
                        "NAME" => text(l) == *name,
                        "STRING" => word_runs(&text(l)).any(|w| w == name),
                        _ => false,
                    }
            })
        })
        .map(|(name, node)| {
            let span = child(node, "name").map_or(node.children[0].span, |n| n.span);
            Hit::with(span, name)
        })
        .collect()
}

/// The check of the source `problem` names, or `None` when the problem is unknown.
pub fn source_check(problem: &str) -> Option<FindBoxed> {
    let find: FindBoxed = match problem {
        "unused-function-argument" => Box::new(|r, _| unused_parameters(r, Kind::Function)),
        "unused-method-argument" => Box::new(|r, _| unused_parameters(r, Kind::Method)),
        "unused-class-method-argument" => Box::new(|r, _| unused_parameters(r, Kind::ClassMethod)),
        "unused-static-method-argument" => Box::new(|r, _| unused_parameters(r, Kind::StaticMethod)),
        "unused-lambda-argument" => Box::new(|r, _| unused_lambda_parameters(r)),
        "parameter-assignment" => Box::new(|r, _| parameter_assignment(r)),
        "multiple-string-literals" => Box::new(multiple_string_literals),
        "implicit-class-var-in-dataclass" => Box::new(|r, _| implicit_class_var_in_dataclass(r)),
        "unused-async" => Box::new(|r, _| unused_async(r)),
        "cancel-scope-no-checkpoint" => Box::new(|r, _| cancel_scope_no_checkpoint(r)),
        "no-self-use" => Box::new(|r, _| no_self_use(r)),
        "class-as-data-structure" => Box::new(|r, _| class_as_data_structure(r)),
        "pytest-fixture-param-without-value" => Box::new(|r, _| pytest_fixture_param_without_value(r)),
        "overload-with-docstring" => Box::new(|r, _| overload_with_docstring(r)),
        "unnecessary-if" => Box::new(|r, _| unnecessary_if(r)),
        "used-dummy-variable" => Box::new(|r, _| used_dummy_variable(r)),
        "unused-private-type-var" => Box::new(|r, _| unused_private(r, "type-var")),
        "unused-private-type-alias" => Box::new(|r, _| unused_private(r, "type-alias")),
        "unused-private-protocol" => Box::new(|r, _| unused_private(r, "protocol")),
        "unused-private-typed-dict" => Box::new(|r, _| unused_private(r, "typed-dict")),
        _ => return None,
    };
    Some(find)
}
