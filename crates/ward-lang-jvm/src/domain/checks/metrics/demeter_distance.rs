//! How far from the code each value is, for the law of Demeter. A distance is one more than the
//! reads of getters and of fields of other objects that lead to the value, so each value carries
//! those reads, and the one that takes it over the limit is where the finding goes. A read counts
//! once on a path: a loop that reads `n = n.getNext()` again stays where it was, which also makes
//! the values of the locals settle.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::metrics::demeter_sources::Sources;
use crate::domain::checks::jnodes::name;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{AccessKind, ControlFlowGraph, Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text};
use ward_analysis_engine::domain::flow::{AccessSite, ReachingDefinitions};
use ward_analysis_engine::domain::regex::JavaRegex;

const EXPRESSION: &str = "expression";
const PRIMARY: &str = "primary";
const METHOD_CALL: &str = "methodCall";
const SWITCH: &str = "switchExpression";
const CLONE: &str = "clone";
/// The parts of `receiver . member` and of `array [ index ]`.
const MEMBER_PARTS: usize = 3;
const ELEMENT_PARTS: usize = 4;
/// The parts of `condition ? first : second`.
const TERNARY_PARTS: usize = 5;

/// A read of a getter or of a field that takes a value one object farther away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Step {
    /// Where.
    pub at: Span,
    /// The type of the object it reads.
    pub through: String,
}

/// The reads that lead to a value, the nearest first; at most `limit`, which is enough to say
/// that the value is too far.
type Path = Vec<Step>;

/// The distances of the values of one file.
pub(super) struct Distances<'a> {
    types: &'a UnitTypeFacts,
    trusted: &'a [JavaRegex],
    limit: usize,
    sources: Sources<'a>,
    locals: Locals<'a>,
    /// What each local holds, by the start of the name that a write of it declares or assigns.
    written: RefCell<HashMap<usize, Path>>,
}

impl<'a> Distances<'a> {
    pub(super) fn new(
        root: &'a SyntaxNode,
        types: &'a UnitTypeFacts,
        graphs: &'a [ControlFlowGraph],
        trusted: &'a [JavaRegex],
        limit: usize,
    ) -> Self {
        let distances = Self {
            types,
            trusted,
            limit,
            sources: Sources::of(root),
            locals: Locals::of(graphs),
            written: RefCell::default(),
        };
        distances.settle();
        distances
    }

    /// The read that takes `value` farther than the limit, none when it is near enough.
    pub(super) fn over(&self, value: &SyntaxNode) -> Option<Step> {
        self.path(value).into_iter().nth(self.limit - 1)
    }

    /// Gives every local the longest path of the values it is given, until none grows; a path only
    /// grows and is at most `limit` long, so this ends.
    fn settle(&self) {
        let mut grew = true;
        while grew {
            grew = false;
            for (start, value) in self.sources.values() {
                let path = self.path(value);
                let mut written = self.written.borrow_mut();
                if path.len() > written.get(start).map_or(0, Vec::len) {
                    written.insert(*start, path);
                    grew = true;
                }
            }
        }
    }

    /// The reads that lead to the value of `expression`.
    fn path(&self, expression: &SyntaxNode) -> Path {
        if self.sources.is_of_enclosing_class(expression, self.types) {
            return Path::new();
        }
        match expression.children.as_slice() {
            [only] => self.single(only, expression),
            [receiver, dot, member] if dot.kind == "'.'" => self.member(expression, receiver, member),
            parts => self.composed(parts),
        }
    }

    fn single(&self, only: &SyntaxNode, expression: &SyntaxNode) -> Path {
        match only.kind.as_str() {
            PRIMARY => self.primary(only, expression),
            SWITCH => self.longest(&switch_values(only)),
            // an own method, a creation, a lambda or a method reference
            _ => Path::new(),
        }
    }

    fn primary(&self, primary: &SyntaxNode, expression: &SyntaxNode) -> Path {
        match primary.children.as_slice() {
            [identifier] if identifier.kind == "identifier" => self.name_read(identifier, expression),
            [_, inner, _] if inner.kind == EXPRESSION => self.path(inner),
            _ => Path::new(),
        }
    }

    /// A local, a pattern variable, or else a field of the class or the name of a class.
    fn name_read(&self, identifier: &SyntaxNode, expression: &SyntaxNode) -> Path {
        let written = text(identifier);
        match self.locals.reaching(&written, &identifier.span, &self.sources) {
            Some(writes) => {
                let held = self.written.borrow();
                let paths = writes.filter_map(|write| held.get(&write.access.span.start_offset()));
                paths.max_by_key(|path| path.len()).cloned().unwrap_or_default()
            }
            None => self.sources.pattern(&written, expression.span.start_offset()).map_or_else(Path::new, |tested| self.path(tested)),
        }
    }

    fn member(&self, expression: &SyntaxNode, receiver: &SyntaxNode, member: &SyntaxNode) -> Path {
        if is_self(receiver) || !matches!(member.kind.as_str(), METHOD_CALL | "identifier") {
            return Path::new();
        }
        if member.kind == METHOD_CALL && makes(expression, member, self.types) {
            return Path::new();
        }
        let mut path = self.path(receiver);
        if read_of(expression).is_some() && path.len() < self.limit {
            add_step(&mut path, expression, step_through(receiver, self.types, self.trusted));
        }
        path
    }

    /// An element, a cast, a conditional or an assignment; any other operator makes a new value.
    fn composed(&self, parts: &[SyntaxNode]) -> Path {
        match parts {
            [array, open, _, _] if open.kind == "'['" && parts.len() == ELEMENT_PARTS => self.path(array),
            [open, .., value] if open.kind == "'('" && value.kind == EXPRESSION => self.path(value),
            [_, question, first, _, second] if question.kind == "'?'" && parts.len() == TERNARY_PARTS => self.longest(&[first, second]),
            [_, assign, value] if assign.kind == "'='" && parts.len() == MEMBER_PARTS => self.path(value),
            _ => Path::new(),
        }
    }

    fn longest(&self, values: &[&SyntaxNode]) -> Path {
        values.iter().map(|value| self.path(value)).max_by_key(Vec::len).unwrap_or_default()
    }
}

/// How many of `expressions` read a getter or a field of an object the project declares, which
/// bounds how far any value of the file can be.
pub(super) fn reads_in(expressions: &[Visit<'_>], types: &UnitTypeFacts) -> usize {
    expressions
        .iter()
        .filter_map(|visit| read_of(visit.node))
        .filter(|receiver| types.reach_of(&receiver.span).is_some())
        .count()
}

/// Whether a call makes the object it gives: a static method or `clone()`.
fn makes(expression: &SyntaxNode, call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    name(call) == CLONE || types.call_target(&expression.span).is_some_and(|target| target.is_static)
}

/// The name of the type of `receiver`, when it is an object of the project that is not trusted,
/// whose getters and fields take a value one object farther.
fn step_through(receiver: &SyntaxNode, types: &UnitTypeFacts, trusted: &[JavaRegex]) -> Option<String> {
    let through = types.type_of(&receiver.span).filter(|_| types.reach_of(&receiver.span).is_some())?;
    let skipped = trusted.iter().any(|pattern| pattern.is_whole_match(&through.name));
    (!skipped).then(|| through.display())
}

/// Adds the read of `expression` through `through` to `path`, once.
fn add_step(path: &mut Path, expression: &SyntaxNode, through: Option<String>) {
    let Some(through) = through else { return };
    if !path.iter().any(|step| step.at == expression.span) {
        path.push(Step { at: expression.span, through });
    }
}

/// The receiver of a read of a getter (`get` or `is` without arguments) or of a field.
fn read_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let [receiver, dot, member] = expression.children.as_slice() else { return None };
    if receiver.kind != EXPRESSION || dot.kind != "'.'" || is_self(receiver) {
        return None;
    }
    let reads = match member.kind.as_str() {
        "identifier" => true,
        METHOD_CALL => is_getter(&name(member)) && call_arguments(expression).is_empty(),
        _ => false,
    };
    reads.then_some(receiver)
}

/// Whether the expression is `this`, `super` or `Outer.this`.
fn is_self(expression: &SyntaxNode) -> bool {
    match expression.children.as_slice() {
        [primary] if primary.kind == PRIMARY => matches!(text(primary).as_str(), "this" | "super"),
        [_, _, this] => this.kind == "'this'",
        _ => false,
    }
}

/// `get` or `is` followed by an upper-case letter.
fn is_getter(method: &str) -> bool {
    ["get", "is"].iter().any(|prefix| {
        method
            .strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
            .is_some_and(char::is_uppercase)
    })
}

/// The values a `switch` expression can give: the expression of an arrow rule and what each
/// `yield` gives.
fn switch_values(switch: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending: Vec<&SyntaxNode> = switch.children.iter().collect();
    while let Some(node) = pending.pop() {
        match node.kind.as_str() {
            SWITCH | "lambdaExpression" | "classBody" => {}
            "switchLabeledRule" => {
                found.extend(arrow_value(node));
                pending.extend(node.children.iter());
            }
            "statement" if node.children.first().is_some_and(|first| first.kind == "'yield'") => {
                found.extend(node.children.iter().find(|child| child.kind == EXPRESSION));
            }
            _ => pending.extend(node.children.iter()),
        }
    }
    found
}

/// The expression of `case ... -> expression;`.
fn arrow_value(rule: &SyntaxNode) -> Option<&SyntaxNode> {
    rule.children.iter().find(|child| child.kind == "'->'")?;
    let outcome = rule.children.iter().find(|child| child.kind == "switchRuleOutcome")?;
    let statement = outcome.children.first()?.children.iter().find(|child| child.kind == "statement")?;
    statement.children.first().filter(|first| first.kind == EXPRESSION)
}

/// The reads of locals that the graphs of a file hold.
struct Locals<'a> {
    graphs: &'a [ControlFlowGraph],
    /// The definitions of each graph, solved when a read of it is first asked for.
    solved: Vec<OnceCell<ReachingDefinitions>>,
    /// The reads by the start of the name.
    reads: HashMap<usize, (usize, AccessSite)>,
    /// What a lambda or a class body captures, by name and the start and end of that body.
    captures: HashMap<(String, usize, usize), (usize, AccessSite)>,
}

impl<'a> Locals<'a> {
    fn of(graphs: &'a [ControlFlowGraph]) -> Self {
        let mut reads = HashMap::new();
        let mut captures = HashMap::new();
        for (number, graph) in graphs.iter().enumerate() {
            for block in graph.blocks() {
                for (index, access) in block.accesses.iter().enumerate() {
                    let site = AccessSite { block: block.id, index, access: access.clone() };
                    let span = access.span;
                    match access.kind {
                        AccessKind::Read => {
                            reads.insert(span.start_offset(), (number, site));
                        }
                        AccessKind::Capture => {
                            captures.insert((access.name.to_string(), span.start_offset(), span.end_offset()), (number, site));
                        }
                        _ => {}
                    }
                }
            }
        }
        Self { graphs, solved: graphs.iter().map(|_| OnceCell::new()).collect(), reads, captures }
    }

    /// The writes that may reach the read of the local `name` at `span`, none when `name` is no
    /// local: the read is one of its own body or one that a lambda or class body around it
    /// captures.
    fn reaching(
        &self,
        name: &str,
        span: &Span,
        sources: &Sources<'_>,
    ) -> Option<impl Iterator<Item = &AccessSite>> {
        let own = self.reads.get(&span.start_offset()).filter(|(_, site)| site.access.name == name);
        let found = own.or_else(|| {
            sources
                .bodies_around(span.start_offset())
                .find_map(|(start, end)| self.captures.get(&(name.to_owned(), start, end)))
        });
        let (graph, site) = found?;
        // the guards of the lowering narrow a value without giving it another one
        let solved = self.solved[*graph].get_or_init(|| ReachingDefinitions::observed(&self.graphs[*graph]));
        Some(solved.reaching(site))
    }
}
