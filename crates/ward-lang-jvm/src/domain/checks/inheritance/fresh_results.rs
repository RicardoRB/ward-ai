//! Which methods of a file only compute a new value of their own class, so that dropping the
//! result loses the whole work: the method has a body that changes nothing that was there before,
//! every `return` gives a new object or `this`, and at least one gives a new object.
use crate::domain::checks::jnodes::type_text;
use crate::domain::checks::members;
use crate::domain::checks::classes::initialization::simple_name;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const CLASS: &str = "classDeclaration";
const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
/// Calls that only test their arguments.
const TESTS: [&str; 6] = ["requireNonNull", "checkNotNull", "checkArgument", "checkState", "notNull", "isTrue"];
/// Calls that change their receiver although their result is used.
const MUTATORS: [&str; 8] = ["add", "put", "remove", "poll", "pop", "next", "getAndIncrement", "incrementAndGet"];

/// A method of a class: its parameter types as simple names, and whether it is pure.
struct Signature {
    parameters: Vec<String>,
    pure: bool,
}

/// The methods of every class of the file, by class name and method name.
pub(super) struct FreshMethods(BTreeMap<(String, String), Vec<Signature>>);

impl FreshMethods {
    /// Reads the classes of `root`.
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut all: BTreeMap<(String, String), Vec<Signature>> = BTreeMap::new();
        for visit in visits(root, &|kind| kind == CLASS) {
            let class = visit.node.child("identifier").map(text).unwrap_or_default();
            let declared = declared_methods(visit.node);
            for method in &declared {
                let pure = returns_type(method, &class) && is_pure(method, &declared, &mut BTreeSet::new());
                all.entry((class.clone(), name_of(method))).or_default().push(Signature {
                    parameters: parameter_types(method),
                    pure,
                });
            }
        }
        Self(all)
    }

    /// Whether the call of `name` of `class` with these parameter types reaches only pure methods:
    /// the one with that signature, or, when none has it, every one with as many parameters.
    pub(super) fn is_pure(&self, class: &str, name: &str, parameters: &[String]) -> bool {
        let Some(named) = self.0.get(&(class.to_owned(), name.to_owned())) else {
            return false;
        };
        let exact: Vec<&Signature> = named.iter().filter(|s| s.parameters == parameters).collect();
        let reached = if exact.is_empty() {
            named.iter().filter(|s| s.parameters.len() == parameters.len()).collect()
        } else {
            exact
        };
        !reached.is_empty() && reached.iter().all(|s| s.pure)
    }
}

fn declared_methods(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .flat_map(|member| member.children.iter())
        .filter(|child| child.kind == "memberDeclaration")
        .flat_map(|child| child.children.iter())
        .filter_map(|child| match child.kind.as_str() {
            "genericMethodDeclaration" => child.child(members::METHOD),
            kind => (kind == members::METHOD).then_some(child),
        })
        .collect()
}

fn name_of(method: &SyntaxNode) -> String {
    method.child("identifier").map(text).unwrap_or_default()
}

fn returns_type(method: &SyntaxNode, class: &str) -> bool {
    method.child("typeTypeOrVoid")
        .map(|written| simple_name(&type_text(written)))
        .is_some_and(|written| written == class)
}

fn parameter_types(method: &SyntaxNode) -> Vec<String> {
    let Some(list) = method.child("formalParameters") else {
        return Vec::new();
    };
    visits(list, &|kind| kind == "formalParameter")
        .iter()
        .map(|visit| {
            let written = visit.node.child("typeType").map(|t| simple_name(&type_text(t))).unwrap_or_default();
            let dots = visit.node.children.iter().any(|child| text(child) == "...");
            if dots { format!("{written}[]") } else { written }
        })
        .collect()
}

/// The nodes of the body, leaving out lambdas and the bodies of local and anonymous classes.
fn own_nodes(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = vec![node];
    for child in &node.children {
        if child.kind != "lambdaExpression" && child.kind != "classBody" {
            out.extend(own_nodes(child));
        }
    }
    out
}

/// One method body, read for what it creates and what it changes.
struct Body<'a, 'b> {
    nodes: Vec<&'a SyntaxNode>,
    methods: &'b [&'a SyntaxNode],
    /// The locals that only ever hold new objects.
    fresh: BTreeSet<String>,
}

fn is_pure<'a>(method: &'a SyntaxNode, methods: &[&'a SyntaxNode], seen: &mut BTreeSet<usize>) -> bool {
    let Some(block) = method.child("methodBody").and_then(|body| body.child("block")) else {
        return false;
    };
    if !seen.insert(method.span.start_offset()) {
        return false;
    }
    let mut body = Body {
        nodes: own_nodes(block),
        methods,
        fresh: BTreeSet::new(),
    };
    body.fresh = body.fresh_locals(seen);
    body.changes_nothing(block) && body.returns_new(seen)
}

impl<'a> Body<'a, '_> {
    fn returns_new(&self, seen: &mut BTreeSet<usize>) -> bool {
        let returned: Vec<&SyntaxNode> = self
            .nodes
            .iter()
            .filter(|node| node.kind == "statement" && starts_with(node, "return"))
            .filter_map(|node| node.child(EXPRESSION))
            .collect();
        returned.iter().all(|value| is_this(value) || self.is_new(value, seen))
            && returned.iter().any(|value| !is_this(value))
    }

    /// Whether the value is an object that this call of the method made.
    fn is_new(&self, value: &SyntaxNode, seen: &mut BTreeSet<usize>) -> bool {
        match value.children.as_slice() {
            [first, ..] if text(first) == "new" => true,
            [_, question, yes, _, no] if text(question) == "?" => self.is_new(yes, seen) && self.is_new(no, seen),
            [only] if only.kind == METHOD_CALL => self.calls_pure(only, seen),
            [this, dot, call] if is_this(this) && text(dot) == "." && call.kind == METHOD_CALL => {
                self.calls_pure(call, seen)
            }
            [only] if only.kind == "primary" => match only.children.as_slice() {
                [open, inner, _] if text(open) == "(" => self.is_new(inner, seen),
                _ => self.fresh.contains(&text(only)),
            },
            _ => false,
        }
    }

    /// Whether a call of a method of the class reaches only pure methods of that name and arity.
    fn calls_pure(&self, call: &SyntaxNode, seen: &mut BTreeSet<usize>) -> bool {
        let name = name_of(call);
        let count = argument_count(call);
        let named: Vec<&SyntaxNode> = self
            .methods
            .iter()
            .filter(|method| name_of(method) == name && parameter_types(method).len() == count)
            .copied()
            .collect();
        !named.is_empty() && named.iter().all(|method| is_pure(method, self.methods, seen))
    }

    /// The declared locals whose initializer and every assignment are new objects.
    fn fresh_locals(&self, seen: &mut BTreeSet<usize>) -> BTreeSet<String> {
        let mut values: BTreeMap<String, Vec<&SyntaxNode>> = BTreeMap::new();
        for node in &self.nodes {
            match node.kind.as_str() {
                "variableDeclarator" => {
                    let name = node.child("variableDeclaratorId").map(text).unwrap_or_default();
                    let found = values.entry(name).or_default();
                    found.extend(node.child("variableInitializer").and_then(|value| value.child(EXPRESSION)));
                }
                EXPRESSION => {
                    if let [target, operator, value] = node.children.as_slice()
                        && text(operator) == "="
                        && let Some(found) = values.get_mut(&text(target))
                    {
                        found.push(value);
                    }
                }
                _ => {}
            }
        }
        values
            .into_iter()
            .filter(|(_, found)| !found.is_empty() && found.iter().all(|value| self.is_new(value, seen)))
            .map(|(name, _)| name)
            .collect()
    }

    /// Whether no statement calls for its effect, and no assignment or mutator reaches anything
    /// but a local or a new object.
    fn changes_nothing(&self, block: &SyntaxNode) -> bool {
        let locals: BTreeSet<String> = visits(block, &|kind| kind == "variableDeclaratorId")
            .iter()
            .map(|visit| text(visit.node))
            .collect();
        visits(block, &|kind| kind == "statement" || kind == EXPRESSION)
            .iter()
            .all(|visit| {
                let node = visit.node;
                if node.kind == "statement" {
                    !self.calls_for_effect(node)
                } else {
                    !self.assigns_outside(node, &locals) && !self.mutates_outside(node)
                }
            })
    }

    /// Whether the statement is a call whose work is not on a new object.
    fn calls_for_effect(&self, statement: &SyntaxNode) -> bool {
        let [call, end] = statement.children.as_slice() else {
            return false;
        };
        if text(end) != ";" || call.kind != EXPRESSION {
            return false;
        }
        call.children.last().is_some_and(|last| {
            last.kind == METHOD_CALL && !TESTS.contains(&name_of(last).as_str()) && !self.on_fresh(call)
        })
    }

    /// Whether the call chain starts at a local that holds a new object, or at `new` itself.
    fn on_fresh(&self, call: &SyntaxNode) -> bool {
        match call.children.first() {
            Some(first) if text(first) == "new" => true,
            Some(first) if first.kind == EXPRESSION => self.on_fresh(first),
            Some(first) if first.kind == "primary" => self.fresh.contains(&text(first)),
            _ => false,
        }
    }

    fn assigns_outside(&self, node: &SyntaxNode, locals: &BTreeSet<String>) -> bool {
        let [target, operator, _] = node.children.as_slice() else {
            return false;
        };
        let written = text(operator);
        let assigns = written.ends_with('=') && !matches!(written.as_str(), "==" | "!=" | "<=" | ">=");
        assigns && !locals.contains(&text(target)) && !self.fresh.contains(&root(target))
    }

    fn mutates_outside(&self, node: &SyntaxNode) -> bool {
        matches!(node.children.as_slice(), [receiver, _, call]
            if call.kind == METHOD_CALL
            && MUTATORS.contains(&name_of(call).as_str())
            && !self.fresh.contains(&root(receiver)))
    }
}

/// The first name of an access path: `copy` in `copy.values[0]`.
fn root(expression: &SyntaxNode) -> String {
    leaves(expression).first().map(|leaf| leaf_text(leaf).to_owned()).unwrap_or_default()
}

fn starts_with(node: &SyntaxNode, keyword: &str) -> bool {
    node.children.first().is_some_and(|first| text(first) == keyword)
}

fn is_this(expression: &SyntaxNode) -> bool {
    text(expression) == "this"
}

fn argument_count(call: &SyntaxNode) -> usize {
    call.child("arguments")
        .and_then(|arguments| arguments.child("expressionList"))
        .map_or(0, |list| list.children.iter().filter(|c| c.kind == EXPRESSION).count())
}
