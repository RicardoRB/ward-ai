//! Blocking calls on a thread queue or a threading primitive inside a coroutine.
//!
//! A receiver counts as known only when the file says what it is: a parameter annotated with the
//! type, a name assigned from the constructor, or `self.x` assigned in the class. A receiver of any
//! other origin, or one bound in more than one way, is left alone.
use super::batch14::{Call, in_async_function, is_keyword, is_splat, parse_call, resolve, tokens};
use super::bodies::{SCOPES, own};
use super::helpers::{binding_targets, binding_value, module_definitions, of_kinds};
use super::support::Hit;
use crate::domain::flow::{Aliases, import_aliases};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Queue,
    /// `queue.SimpleQueue`, whose `put` never blocks.
    UnboundedQueue,
    Lock,
    Event,
    Condition,
    Barrier,
}

const TYPES: [(&str, Kind); 14] = [
    ("queue.Queue", Kind::Queue),
    ("queue.LifoQueue", Kind::Queue),
    ("queue.PriorityQueue", Kind::Queue),
    ("queue.SimpleQueue", Kind::UnboundedQueue),
    ("multiprocessing.Queue", Kind::Queue),
    ("multiprocessing.JoinableQueue", Kind::Queue),
    ("multiprocessing.SimpleQueue", Kind::Queue),
    ("threading.Lock", Kind::Lock),
    ("threading.RLock", Kind::Lock),
    ("threading.Semaphore", Kind::Lock),
    ("threading.BoundedSemaphore", Kind::Lock),
    ("threading.Event", Kind::Event),
    ("threading.Condition", Kind::Condition),
    ("threading.Barrier", Kind::Barrier),
];

fn kind_of_type(name: &str) -> Option<Kind> {
    TYPES.iter().find(|(known, _)| *known == name).map(|(_, kind)| *kind)
}

/// What one binding of a name says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Known(Kind),
    Unknown,
}

impl From<Option<Kind>> for Origin {
    fn from(kind: Option<Kind>) -> Self {
        kind.map_or(Self::Unknown, Self::Known)
    }
}

/// How the file binds a name: what each binding gives.
type Bindings = Vec<Origin>;

struct Env<'t> {
    root: &'t SyntaxNode,
    aliases: Aliases,
    defined: BTreeSet<String>,
}

/// The kind a written annotation names, `queue.Queue[int]` included.
fn dotted_annotation(words: &[String]) -> Option<Vec<String>> {
    let mut path = Vec::new();
    let mut at = 0;
    loop {
        let word = words.get(at)?;
        if !crate::domain::syntax::is_identifier(word) {
            return None;
        }
        path.push(word.clone());
        match words.get(at + 1).map(String::as_str) {
            Some(".") => at += 2,
            None | Some("[") => return Some(path),
            Some(_) => return None,
        }
    }
}

/// The agreed kind of a name's bindings, or none when any of them is unknown or they differ.
fn agreed(bindings: &Bindings) -> Option<Kind> {
    let Origin::Known(first) = *bindings.first()? else { return None };
    bindings.iter().all(|b| *b == Origin::Known(first)).then_some(first)
}

/// Whether an assignment statement unpacks several targets that include the one asked for.
fn unpacks(statement: &SyntaxNode, target: &[String]) -> bool {
    let assigns = statement.children.iter().any(|c| c.children.is_empty() && tokens(c) == ["="]);
    let Some(name) = target.last() else { return false };
    assigns
        && statement.children.first().is_some_and(|first| {
            let words = tokens(first);
            words.iter().any(|w| w == ",") && words.contains(name)
        })
}

impl Env<'_> {
    fn annotation_kind(&self, words: &[String]) -> Option<Kind> {
        let path = dotted_annotation(words)?;
        kind_of_type(&resolve(&path, &self.aliases, &self.defined)?)
    }

    fn constructor_kind(&self, value: &SyntaxNode) -> Option<Kind> {
        let call = parse_call(value)?;
        if call.awaited || !call.after.is_empty() {
            return None;
        }
        kind_of_type(&resolve(&call.path, &self.aliases, &self.defined)?)
    }

    /// The kind one assignment statement gives its target, or none when it is not that target.
    fn statement_kind(&self, statement: &SyntaxNode, target: &[String]) -> Option<Origin> {
        let first = statement.children.first()?;
        let written = tokens(first);
        if binding_targets(statement).iter().any(|t| tokens(t) == target) {
            let value = binding_value(statement);
            let annotation = statement.children.get(1).filter(|a| a.kind == "annassign").and_then(|a| a.children.get(1));
            return Some(
                self.constructor_kind(value)
                    .or_else(|| annotation.and_then(|a| self.annotation_kind(&tokens(a))))
                    .into(),
            );
        }
        let annotated = statement.children.get(1).filter(|a| a.kind == "annassign")?;
        if written == target {
            return Some(annotated.children.get(1).and_then(|a| self.annotation_kind(&tokens(a))).into());
        }
        None
    }

    fn statements_bind(&self, statements: &[&SyntaxNode], target: &[String]) -> Bindings {
        let mut found = Bindings::new();
        for statement in statements {
            if let Some(kind) = self.statement_kind(statement, target) {
                found.push(kind);
            } else if unpacks(statement, target) {
                found.push(Origin::Unknown);
            }
        }
        found
    }

    /// What the parameters of `function` say about `name`.
    fn parameter_bindings(&self, function: &SyntaxNode, name: &str) -> Bindings {
        let Some(parameters) = function.children.iter().find(|c| c.kind == "parameters") else {
            return Bindings::new();
        };
        let written = own(parameters, &["tfpdef"], &[])
            .into_iter()
            .map(tokens)
            .find(|words| words.first().is_some_and(|w| w == name));
        if let Some(words) = written {
            let kind = words.get(1).filter(|w| *w == ":").and_then(|_| self.annotation_kind(&words[2..]));
            return vec![kind.into()];
        }
        if tokens(parameters).iter().any(|w| w == name) { vec![Origin::Unknown] } else { Bindings::new() }
    }

    fn function_bindings(&self, function: &SyntaxNode, name: &str) -> Bindings {
        let target = [name.to_owned()];
        let mut found = self.parameter_bindings(function, name);
        found.extend(self.statements_bind(&own(function, &["expr_stmt"], &SCOPES), &target));
        let looped = own(function, &["for_stmt"], &SCOPES).into_iter().any(|l| tokens(l).iter().take_while(|w| *w != "in").any(|w| w == name));
        if looped {
            found.push(Origin::Unknown);
        }
        found
    }

    fn name_kind(&self, visit: &Visit<'_>, name: &str) -> Option<Kind> {
        for function in visit.ancestors.iter().rev().filter(|a| a.kind == "funcdef") {
            let bound = self.function_bindings(function, name);
            if !bound.is_empty() {
                return agreed(&bound);
            }
        }
        let target = [name.to_owned()];
        let module = own(self.root, &["expr_stmt"], &SCOPES);
        agreed(&self.statements_bind(&module, &target))
    }

    fn attribute_kind(&self, visit: &Visit<'_>, attribute: &str) -> Option<Kind> {
        let class = visit.ancestors.iter().rev().find(|a| a.kind == "classdef")?;
        let through_self = ["self".to_owned(), ".".to_owned(), attribute.to_owned()];
        let mut bound = self.statements_bind(&own(class, &["expr_stmt"], &["classdef"]), &through_self);
        let declared = [attribute.to_owned()];
        bound.extend(self.statements_bind(&own(class, &["expr_stmt"], &SCOPES), &declared));
        agreed(&bound)
    }

    fn receiver_kind(&self, visit: &Visit<'_>, receiver: &[String]) -> Option<Kind> {
        match receiver {
            [name] => self.name_kind(visit, name),
            [owner, attribute] if owner == "self" => self.attribute_kind(visit, attribute),
            _ => None,
        }
    }

    fn reports(&self, visit: &Visit<'_>) -> bool {
        let Some(call) = parse_call(visit.node) else { return false };
        let Some((method, receiver)) = call.path.split_last() else { return false };
        if call.awaited || receiver.is_empty() || !in_async_function(visit) {
            return false;
        }
        self.receiver_kind(visit, receiver).is_some_and(|kind| blocks(kind, method, &call))
    }
}

/// Whether the call passes `False` for the flag that makes it return at once.
fn declines_to_block(call: &Call, position: usize, keyword: &str) -> bool {
    if call.arguments.iter().any(|a| is_splat(a)) {
        return true;
    }
    let named = call.arguments.iter().any(|a| is_keyword(a) && a[0] == keyword && a[2..] == ["False"]);
    let positional = call.arguments.iter().filter(|a| !is_keyword(a)).nth(position);
    named || positional.is_some_and(|a| a.as_slice() == ["False"])
}

fn blocks(kind: Kind, method: &str, call: &Call) -> bool {
    match (kind, method) {
        (Kind::Queue | Kind::UnboundedQueue, "get") => !declines_to_block(call, 0, "block"),
        (Kind::Queue, "put") => !declines_to_block(call, 1, "block"),
        (Kind::Queue, "join") | (Kind::Event | Kind::Condition | Kind::Barrier, "wait") => true,
        (Kind::Lock | Kind::Condition, "acquire") => !declines_to_block(call, 0, "blocking"),
        _ => false,
    }
}

/// A `get`, `put`, `join`, `acquire` or `wait` that blocks a thread, called in a coroutine on a
/// thread queue or a threading primitive the file shows the type of.
#[must_use]
pub fn blocking_queue_call(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let env = Env {
        root,
        aliases: import_aliases(root, Some(unit.path())),
        defined: module_definitions(root).into_keys().collect(),
    };
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|visit| env.reports(visit))
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}
