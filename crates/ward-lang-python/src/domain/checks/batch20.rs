//! Backslash continuations inside brackets, files without code, counters kept by hand, yields inside
//! `with` blocks of async generators, chains of comparisons that return constants, `__exit__`
//! annotations, the order of a Django model body, FastAPI route declarations and assignments that
//! only feed a `yield`.
use super::scope_names::FileNames;
use super::statements::body;
use super::batch16::{assigned_name, declared_outside};
use super::bodies::{child, own};
use super::helpers::{bare_name, decorator_names_near, is_token, of_kinds, unwrap_any};
use crate::domain::summary::origins::Origins;
use super::support::Hit;
use crate::domain::places::Places;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The fewest tests that make the same call for the check to apply.
const MIN_REPEATED_TESTS: usize = 3;
/// The parameters of `__exit__(self, exc_type, exc, traceback)`, `self` included.
const EXIT_PARAMETERS: usize = 4;
/// The place of a method in the order of a model: `__str__`, `save`, `get_absolute_url`, then the other methods.
const STR_RANK: u8 = 3;
const SAVE_RANK: u8 = 4;
const ABSOLUTE_URL_RANK: u8 = 5;
const OTHER_METHOD_RANK: u8 = 6;
/// The fewest tokens before the opening parenthesis of `app.route(`: the application, a dot, the method and one before.
const MIN_ROUTE_OPEN_INDEX: usize = 4;
/// How many tokens before the opening parenthesis the application name stands in `app.route(`.
const APPLICATION_DISTANCE: usize = 3;

// ---- backslash continuations ----

/// The offset in `gap` of a backslash that ends a line, skipping what a comment holds.
fn backslash_continuation(gap: &str) -> Option<usize> {
    let mut chars = gap.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '#' => chars.by_ref().take_while(|(_, d)| *d != '\n').for_each(drop),
            '\\' if gap[at + 1..].starts_with('\n') || gap[at + 1..].starts_with("\r\n") => return Some(at),
            _ => {}
        }
    }
    None
}

/// A backslash that continues a line inside brackets, which continue it already.
#[must_use]
pub fn redundant_backslash(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    redundant_backslashes(root, unit, &Places::new(unit.text()))
}

/// The finder with the places of the file.
pub fn redundant_backslashes(root: &SyntaxNode, unit: &SourceUnit, places: &Places<'_>) -> Vec<Hit> {
    let source = unit.text();
    let mut depth = 0_usize;
    let mut found = Vec::new();
    for pair in leaves(root).windows(2) {
        match text(pair[0]).as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            _ => {}
        }
        let (from, to) = (pair[0].span.end_offset(), pair[1].span.start_offset());
        let Some(gap) = source.get(from..to).filter(|_| depth > 0) else { continue };
        if let Some(at) = backslash_continuation(gap)
            && let Some(span) = places.span(from + at..from + at + 1)
        {
            found.push(Hit::at(span));
        }
    }
    found
}

// ---- files without code ----

/// A file that holds comments and blank lines only.
#[must_use]
pub fn no_code_in_file(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let first = unit.text().lines().next().unwrap_or_default();
    let span = Span::new(1, 1, 1, first.chars().count() + 1, 0, first.len()).unwrap_or(Span::NOWHERE);
    let empty = !root.children.iter().any(|c| c.kind == "stmt");
    if empty && !unit.text().trim().is_empty() { vec![Hit::at(span)] } else { Vec::new() }
}

// ---- counters kept by hand ----

fn is_number(node: &SyntaxNode) -> bool {
    unwrap_any(node).kind == "NUMBER"
}

/// The name `name += 1` counts, when the statement is exactly that.
fn incremented(statement: &SyntaxNode) -> Option<String> {
    let [target, operator, step] = statement.children.as_slice() else { return None };
    (statement.kind == "expr_stmt" && text(operator) == "+=" && text(step) == "1").then(|| bare_name(target))?
}

fn starts_at_number(statement: &SyntaxNode, name: &str) -> bool {
    let [target, equals, value] = statement.children.as_slice() else { return false };
    statement.kind == "expr_stmt" && is_token(equals, "=") && bare_name(target).as_deref() == Some(name) && is_number(value)
}

fn counters_of_loop(before: &[&SyntaxNode], looped: &SyntaxNode) -> Vec<Hit> {
    let (Some(block), Some(target)) = (child(looped, "block"), looped.children.get(1)) else { return Vec::new() };
    let written = own(looped, &["expr_stmt"], &[]);
    body(block)
        .into_iter()
        .filter_map(|step| Some((step, incremented(step)?)))
        .filter(|(_, name)| text(target) != *name && before.iter().any(|s| starts_at_number(s, name)))
        .filter(|(_, name)| written.iter().filter(|w| w.children.first().is_some_and(|t| text(t) == *name)).count() == 1)
        // A counter nothing in the loop reads is a tally for after the loop; no index replaces it.
        .filter(|(_, name)| leaves(looped).iter().filter(|leaf| text(leaf) == *name).count() > 1)
        .map(|(step, _)| Hit::at(step.span))
        .collect()
}

/// A counter set to a number before a `for` loop and raised by one in the loop's body.
#[must_use]
pub fn enumerate_for_loop(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["block", "file_input"])
        .iter()
        .flat_map(|visit| {
            let statements = body(visit.node);
            let mut found = Vec::new();
            for (at, statement) in statements.iter().enumerate() {
                if statement.kind == "for_stmt" {
                    found.extend(counters_of_loop(&statements[..at], statement));
                }
            }
            found
        })
        .collect()
}

// ---- yield inside with ----

/// The decorators that make an async generator a context manager or a fixture, which the caller
/// closes at a time the decorator chooses.
const MANAGED_BY: [&str; 6] = [
    "contextlib.asynccontextmanager",
    "pytest.fixture",
    "pytest.yield_fixture",
    "pytest_asyncio.fixture",
    "pytest_asyncio.plugin.fixture",
    "async_generator.asynccontextmanager",
];

/// Whether a decorator of the function at `function` in `ancestors` makes it a context manager or a
/// fixture, however the file imports the decorator.
fn is_managed(ancestors: &[&SyntaxNode], function: usize, origins: &Origins) -> bool {
    decorator_names_near(&ancestors[..function])
        .iter()
        .any(|written| MANAGED_BY.contains(&origins.resolve(written).as_str()))
}

/// A `yield` in the body of a `with` statement of an async generator, where the context manager is
/// closed when the generator is, at a time the caller does not choose; not in a generator that a
/// decorator turns into a context manager or a fixture.
#[must_use]
pub fn yield_in_context_manager_in_async_generator(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let origins = Origins::of(root);
    of_kinds(root, &["yield_expr"])
        .into_iter()
        .filter(|visit| {
            let ancestors = &visit.ancestors;
            let Some(function) = ancestors.iter().rposition(|a| a.kind == "funcdef") else { return false };
            let async_function = function > 0 && matches!(ancestors[function - 1].kind.as_str(), "async_stmt" | "async_funcdef");
            let inside = &ancestors[function + 1..];
            let with = inside.iter().rposition(|a| a.kind == "with_stmt");
            async_function
                && with.is_some_and(|at| inside.get(at + 1).is_some_and(|a| a.kind == "block"))
                && !is_managed(ancestors, function, &origins)
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

// ---- comparison chains that return constants ----

fn is_constant(node: &SyntaxNode) -> bool {
    let inner = unwrap_any(node);
    let own = text(inner);
    (inner.kind == "STRING" && !own.starts_with(['f', 'F', 'b', 'B'])) || inner.kind == "NUMBER" || matches!(own.as_str(), "True" | "False" | "None")
}

/// The name and the constant of a condition `name == constant`.
fn tested(condition: &SyntaxNode) -> Option<(String, String)> {
    let comparison = unwrap_any(condition);
    let [left, operator, right] = comparison.children.as_slice() else { return None };
    let name = text(left);
    (comparison.kind == "comparison" && text(operator) == "==" && !name.contains('(') && is_constant(right) && !is_constant(left))
        .then(|| (name, text(right)))
}

fn returns_constant(block: &SyntaxNode) -> bool {
    let statements = body(block);
    let [only] = statements.as_slice() else { return false };
    let [keyword, value] = only.children.as_slice() else { return false };
    only.kind == "return_stmt" && is_token(keyword, "return") && is_constant(value)
}

fn is_lookup(statement: &SyntaxNode) -> bool {
    let mut tests = Vec::new();
    let mut pending = None;
    for part in &statement.children {
        match part.kind.as_str() {
            "block" => {
                let Some(test) = pending.take().or_else(|| is_else(statement, part).then(|| (String::new(), String::new()))) else { return false };
                if !returns_constant(part) {
                    return false;
                }
                tests.push(test);
            }
            _ if is_token(part, "if") || is_token(part, "elif") || is_token(part, "else") || is_token(part, ":") => {}
            _ => match tested(part) {
                Some(test) => pending = Some(test),
                None => return false,
            },
        }
    }
    let tests: Vec<_> = tests.into_iter().filter(|(name, _)| !name.is_empty()).collect();
    let same = tests.iter().all(|(name, _)| *name == tests[0].0);
    let mut constants: Vec<&String> = tests.iter().map(|(_, constant)| constant).collect();
    constants.sort();
    constants.dedup();
    tests.len() >= MIN_REPEATED_TESTS && same && constants.len() == tests.len()
}

/// Whether `block` is the body of the `else` of `statement`.
fn is_else(statement: &SyntaxNode, block: &SyntaxNode) -> bool {
    statement.children.iter().position(|c| std::ptr::eq(c, block)).is_some_and(|at| {
        at >= 2 && is_token(&statement.children[at - 2], "else")
    })
}

/// Three or more `if` and `elif` branches that compare one name with constants and return constants.
#[must_use]
pub fn if_else_dict_lookup(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["if_stmt"])
        .into_iter()
        .filter(|visit| is_lookup(visit.node))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

// ---- exit annotations ----

fn annotation_of(parameter: &SyntaxNode) -> Option<String> {
    text(parameter).split_once(':').map(|(_, annotation)| annotation.to_owned())
}

fn admits_none(annotation: &str) -> bool {
    ["None", "Optional", "Any", "object"].iter().any(|word| annotation.contains(word))
}

/// An annotation of `__exit__` or `__aexit__` that cannot hold the `None` the method receives when
/// the block raised nothing.
#[must_use]
pub fn bad_exit_annotation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| child(visit.node, "name").is_some_and(|n| matches!(text(n).as_str(), "__exit__" | "__aexit__")))
        .filter_map(|visit| child(visit.node, "parameters"))
        .flat_map(|parameters| {
            let all = own(parameters, &["tfpdef"], &[]);
            let received = if all.len() == EXIT_PARAMETERS { &all[1..] } else { &all[..0] };
            received
                .iter()
                .filter(|p| annotation_of(p).is_some_and(|a| !admits_none(&a)))
                .map(|p| Hit::at(p.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

// ---- the body of a Django model ----

fn mentions(root: &SyntaxNode, word: &str) -> bool {
    leaves(root).into_iter().any(|leaf| text(leaf) == word)
}

fn is_model(class: &SyntaxNode) -> bool {
    child(class, "arglist").is_some_and(|bases| text(bases).split(',').any(|base| base.rsplit('.').next() == Some("Model")))
}

fn function_rank(function: &SyntaxNode) -> u8 {
    match child(function, "name").map(text).as_deref() {
        Some("__str__") => STR_RANK,
        Some("save") => SAVE_RANK,
        Some("get_absolute_url") => ABSOLUTE_URL_RANK,
        _ => OTHER_METHOD_RANK,
    }
}

/// The place of a statement in the order of a model: fields, managers, `Meta`, `__str__`, `save`,
/// `get_absolute_url`, then the other methods; `None` for anything else.
fn model_rank(statement: &SyntaxNode) -> Option<u8> {
    match statement.kind.as_str() {
        "classdef" => child(statement, "name").is_some_and(|n| text(n) == "Meta").then_some(2),
        "funcdef" => Some(function_rank(statement)),
        "decorated" => Some(OTHER_METHOD_RANK),
        "expr_stmt" => {
            let [_, equals, value] = statement.children.as_slice() else { return None };
            let call = text(value);
            if !is_token(equals, "=") || !call.contains('(') {
                return None;
            }
            if call.contains("Manager(") {
                Some(1)
            } else {
                call.starts_with("models.").then_some(0)
            }
        }
        _ => None,
    }
}

/// A member of a Django model that stands after a member that belongs after it.
#[must_use]
pub fn django_unordered_body_content_in_model(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if !mentions(root, "django") {
        return Vec::new();
    }
    of_kinds(root, &["classdef"])
        .into_iter()
        .filter(|visit| is_model(visit.node))
        .filter_map(|visit| child(visit.node, "block"))
        .flat_map(|block| {
            let mut highest = 0;
            let mut found = Vec::new();
            for statement in body(block) {
                let Some(rank) = model_rank(statement) else { continue };
                if rank < highest {
                    found.push(Hit::at(statement.span));
                }
                highest = highest.max(rank);
            }
            found
        })
        .collect()
}

// ---- FastAPI routes ----

const ROUTE_METHODS: [&str; 8] = ["get", "post", "put", "delete", "patch", "head", "options", "trace"];

/// A route function with the decorator that declares it.
struct Route<'t> {
    function: &'t SyntaxNode,
    decorator: &'t SyntaxNode,
}

fn function_of(decorated: &SyntaxNode) -> Option<&SyntaxNode> {
    child(decorated, "funcdef").or_else(|| child(decorated, "async_funcdef").and_then(|a| child(a, "funcdef")))
}

/// The names the file binds to a `FastAPI` or `APIRouter` object.
fn applications(root: &SyntaxNode) -> Vec<String> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter_map(|visit| {
            let [target, equals, value] = visit.node.children.as_slice() else { return None };
            let call = text(value);
            (is_token(equals, "=") && (call.starts_with("FastAPI(") || call.starts_with("APIRouter("))).then(|| bare_name(target))?
        })
        .collect()
}

fn is_route(decorator: &SyntaxNode, applications: &[String]) -> bool {
    let tokens: Vec<String> = leaves(decorator).into_iter().map(text).collect();
    let open = tokens.iter().position(|t| t == "(");
    open.is_some_and(|at| at >= MIN_ROUTE_OPEN_INDEX && tokens[at - 2] == "." && ROUTE_METHODS.contains(&tokens[at - 1].as_str()) && applications.contains(&tokens[at - APPLICATION_DISTANCE]))
}

fn routes(root: &SyntaxNode) -> Vec<Route<'_>> {
    if !mentions(root, "fastapi") {
        return Vec::new();
    }
    let applications = applications(root);
    of_kinds(root, &["decorated"])
        .into_iter()
        .flat_map(|visit| {
            let applications = &applications;
            let function = function_of(visit.node);
            let decorators = child(visit.node, "decorators").map(|d| d.children.as_slice()).unwrap_or_default();
            decorators.iter().filter(|d| d.kind == "decorator" && is_route(d, applications)).filter_map(move |decorator| Some(Route { function: function?, decorator }))
        })
        .collect()
}

/// The names between braces in the path a decorator declares, convertors dropped.
fn path_parameters(decorator: &SyntaxNode) -> Vec<String> {
    let tokens = leaves(decorator);
    let Some(open) = tokens.iter().position(|t| text(t) == "(") else { return Vec::new() };
    let Some(path) = tokens.get(open + 1).map(|t| text(t)).filter(|p| p.starts_with(['"', '\''])) else { return Vec::new() };
    path.split('{')
        .skip(1)
        .filter_map(|part| part.split('}').next())
        .map(|name| name.split(':').next().unwrap_or(name).to_owned())
        .collect()
}

/// Whether a parameter of the list takes `name` through the `alias` of a FastAPI `Path`, which a
/// path parameter that is no identifier needs.
fn aliased<'t>(file: &FileNames<'t>, parameters: &'t SyntaxNode, name: &str) -> bool {
    of_kinds(parameters, &["atom_expr"]).iter().any(|call| {
        let [callee @ .., trailer] = call.node.children.as_slice() else { return false };
        let callee: String = callee.iter().map(text).collect();
        file.means(&[], &callee, &["fastapi.Path", "fastapi.params.Path"]) && passes_alias(trailer, name)
    })
}

/// Whether the call of this trailer has the keyword argument `alias` with the string `name`.
fn passes_alias(trailer: &SyntaxNode, name: &str) -> bool {
    let Some(listed) = trailer.children.get(1) else { return false };
    let arguments = if listed.kind == "arglist" { listed.children.iter().collect() } else { vec![listed] };
    arguments.into_iter().any(|argument| {
        let [keyword, _, value] = argument.children.as_slice() else { return false };
        text(keyword) == "alias" && text(value).trim_matches(['"', '\'']) == name
    })
}

/// A path parameter of a route that its function does not take.
#[must_use]
pub fn fast_api_unused_path_parameter(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let file = FileNames::new(root);
    routes(root)
        .into_iter()
        .filter_map(|route| {
            let parameters = child(route.function, "parameters")?;
            let source = text(parameters);
            let delegated = source.contains("**") || source.contains("Depends") || source.contains("Security");
            let taken: Vec<String> = own(parameters, &["tfpdef"], &[]).iter().filter_map(|p| leaves(p).first().map(|n| text(n))).collect();
            let missing = path_parameters(route.decorator)
                .into_iter()
                .find(|name| !taken.contains(name) && !aliased(&file, parameters, name));
            missing.filter(|_| !delegated).map(|name| Hit::with(route.decorator.span, name))
        })
        .collect()
}

/// The text of the `response_model` argument of a decorator.
fn response_model(decorator: &SyntaxNode) -> Option<String> {
    let tokens: Vec<String> = leaves(decorator).into_iter().map(text).collect();
    let start = tokens.windows(2).position(|w| w[0] == "response_model" && w[1] == "=")? + 2;
    let mut depth = 0_i32;
    let mut model = String::new();
    for token in &tokens[start..] {
        match token.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => break,
            ")" | "]" | "}" => depth -= 1,
            "," if depth == 0 => break,
            _ => {}
        }
        model.push_str(token);
    }
    Some(model)
}

/// A route whose `response_model` repeats the return annotation of its function.
#[must_use]
pub fn fast_api_redundant_response_model(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    routes(root)
        .into_iter()
        .filter(|route| {
            let arrow = route.function.children.iter().position(|c| is_token(c, "->"));
            let annotation = arrow.and_then(|at| route.function.children.get(at + 1)).map(text);
            annotation.is_some_and(|a| a != "None" && response_model(route.decorator).is_some_and(|m| m == a))
        })
        .map(|route| Hit::at(route.decorator.span))
        .collect()
}

// ---- assignments that only feed a yield ----

fn yielded_name(statement: &SyntaxNode) -> Option<String> {
    let expression = unwrap_any(statement);
    let [keyword, value] = expression.children.as_slice() else { return None };
    (expression.kind == "yield_expr" && is_token(keyword, "yield")).then(|| bare_name(value))?
}

/// A variable that is assigned a value, yielded by the next statement, and read nowhere after it.
#[must_use]
pub fn unnecessary_assign_before_yield(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["block"])
        .iter()
        .flat_map(|visit| {
            let function = visit.ancestors.iter().rev().find(|a| a.kind == "funcdef").copied();
            body(visit.node)
                .windows(2)
                .filter(|pair| {
                    let (Some(name), Some(function)) = (assigned_name(pair[0]), function) else { return false };
                    let after = pair[1].span.end_offset();
                    yielded_name(pair[1]).as_ref() == Some(&name)
                        && !declared_outside(visit, &name)
                        && !leaves(function).into_iter().any(|l| l.span.start_offset() >= after && text(l) == name)
                })
                .map(|pair| Hit::at(pair[0].span))
                .collect::<Vec<_>>()
        })
        .collect()
}
