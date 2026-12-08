//! Reads the nullness events of a basic block from its syntax: the writes, dereferences, calls,
//! returns and stores of its statements in evaluation order. It does not enter lambdas, class
//! bodies or the guarded side of `&&`, `||` and `?:`, so an event it reports happens whenever the
//! statement runs.

use super::operands::{NullOperands, field_name, is_creation, is_guarded, method_name};
use super::states::Nullity;
use super::syntax::{descendants, first};
use crate::domain::checks::jsyntax::is_assignment;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AccessKind, BasicBlock, FlowEdgeKind, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{first_descendant, text};

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const BINARY: usize = 3;
const INDEX: usize = 4;
const SKIPPED: [&str; 3] = ["lambdaExpression", "classBody", "switchExpression"];
const NESTED: [&str; 9] = [
    "if",
    "for",
    "while",
    "do",
    "try",
    "switch",
    "synchronized",
    "assert",
    "yield",
];

/// What an event does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A local gets a value.
    Write,
    /// A local gets a value that is not tracked.
    Kill,
    /// A local is dereferenced.
    Deref,
    /// A method or constructor is called.
    Call,
    /// A value is returned.
    Return,
    /// A value is stored into a field.
    Store,
    /// A local is compared with null.
    Compare,
    /// Two values are compared for equality.
    Equality,
}

/// An expression as the analysis sees it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operand {
    /// The local it names.
    pub variable: Option<Span>,
    /// Whether it is the literal null.
    pub is_null: bool,
    /// Whether it is never null: a new object, a literal or `this`.
    pub non_null: bool,
}

impl Operand {
    /// An expression the analysis knows nothing about.
    pub(super) const UNKNOWN: Self = Self {
        variable: None,
        is_null: false,
        non_null: false,
    };
}

/// An argument of a call: its value and its expression.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Arg<'a> {
    /// The value.
    pub operand: Operand,
    /// The expression.
    pub node: &'a SyntaxNode,
}

/// One thing a block does to the nullness of its local variables.
#[derive(Debug, Clone)]
pub(crate) struct NullEvent<'a> {
    /// What happens.
    pub kind: Kind,
    /// The declaration of the variable written, killed, dereferenced or compared.
    pub variable: Option<Span>,
    /// The expression the event is about, where a finding about it is reported.
    pub node: Option<&'a SyntaxNode>,
    /// The value written, returned or stored.
    pub operand: Operand,
    /// The arguments of a call.
    pub args: Vec<Arg<'a>>,
    /// The method of a dereferencing call, or the field of a store.
    pub name: String,
}

impl<'a> NullEvent<'a> {
    fn new(kind: Kind, node: Option<&'a SyntaxNode>) -> Self {
        Self {
            kind,
            variable: None,
            node,
            operand: Operand::UNKNOWN,
            args: Vec::new(),
            name: String::new(),
        }
    }

    fn write(variable: Span, node: &'a SyntaxNode, operand: Operand) -> Self {
        Self {
            variable: Some(variable),
            operand,
            ..Self::new(Kind::Write, Some(node))
        }
    }

    fn kill(variable: Span) -> Self {
        Self {
            variable: Some(variable),
            ..Self::new(Kind::Kill, None)
        }
    }

    /// A dereference of `variable` at `node`, by `method` when it matters.
    pub(super) fn deref(variable: Span, node: &'a SyntaxNode, method: &str) -> Self {
        Self {
            variable: Some(variable),
            name: method.to_owned(),
            ..Self::new(Kind::Deref, Some(node))
        }
    }

    fn call(node: &'a SyntaxNode, args: Vec<Arg<'a>>, method: String) -> Self {
        Self {
            args,
            name: method,
            ..Self::new(Kind::Call, Some(node))
        }
    }

    fn valued(kind: Kind, node: &'a SyntaxNode, operand: Operand, name: String) -> Self {
        Self {
            operand,
            name,
            ..Self::new(kind, Some(node))
        }
    }

    fn equality(node: &'a SyntaxNode, left: Arg<'a>, right: Arg<'a>) -> Self {
        Self {
            args: vec![left, right],
            ..Self::new(Kind::Equality, Some(node))
        }
    }

    fn compare(variable: Span, node: &'a SyntaxNode) -> Self {
        Self {
            variable: Some(variable),
            ..Self::new(Kind::Compare, Some(node))
        }
    }
}

/// What a branch condition tells about a variable on each of its branches.
#[derive(Debug, Clone, Copy)]
pub(super) struct Test {
    /// The variable tested.
    pub variable: Span,
    /// What it holds when the condition is true.
    pub on_true: Option<Nullity>,
    /// What it holds when the condition is false.
    pub on_false: Option<Nullity>,
}

/// The events of the nodes of `block`, in evaluation order.
pub(crate) fn of(block: &BasicBlock) -> Vec<NullEvent<'_>> {
    let mut reader = Reader {
        operands: NullOperands::new(block),
        out: block
            .accesses
            .iter()
            .filter(|access| access.kind == AccessKind::Capture)
            .map(|access| NullEvent::kill(access.declaration))
            .collect(),
    };
    block.nodes.iter().for_each(|node| reader.visit(node));
    reader.out
}

/// What the condition that ends `block` says about a variable, if it does.
pub(super) fn test(block: &BasicBlock) -> Option<Test> {
    let branches = block
        .successors
        .iter()
        .any(|edge| matches!(edge.kind, FlowEdgeKind::True | FlowEdgeKind::False));
    let condition = block.nodes.last().filter(|_| branches)?;
    let reader = NullOperands::new(block);
    reader
        .null_test(condition)
        .or_else(|| reader.instance_test(condition))
}

/// The arguments of the call or creation `holder`.
pub(super) fn arguments(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    first_descendant(holder, "arguments", &BTreeSet::new())
        .and_then(|args| first(args, "expressionList"))
        .map(|list| {
            list.children
                .iter()
                .filter(|child| child.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

struct Reader<'a> {
    operands: NullOperands,
    out: Vec<NullEvent<'a>>,
}

impl<'a> Reader<'a> {
    fn visit(&mut self, node: &'a SyntaxNode) {
        if SKIPPED.contains(&node.kind.as_str()) {
            return;
        }
        match node.kind.as_str() {
            "variableDeclarator" => self.declarator(node),
            EXPRESSION => self.expression(node),
            "statement" => self.statement(node),
            _ => node.children.iter().for_each(|child| self.visit(child)),
        }
    }

    fn statement(&mut self, node: &'a SyntaxNode) {
        let parts = &node.children;
        let keyword = parts.first().map(text).unwrap_or_default();
        let second = parts.get(1);
        if keyword == "return"
            && let Some(value) = second.filter(|value| value.kind == EXPRESSION)
        {
            self.visit(value);
            let operand = self.operands.operand(value);
            self.out.push(NullEvent::valued(
                Kind::Return,
                value,
                operand,
                String::new(),
            ));
        } else if keyword == "throw"
            && let Some(thrown) = second
        {
            self.visit(thrown);
        } else if !NESTED.contains(&keyword.as_str()) {
            parts.iter().for_each(|part| self.visit(part));
        }
    }

    fn declarator(&mut self, node: &'a SyntaxNode) {
        let Some(variable) =
            first(node, "variableDeclaratorId").and_then(|id| self.operands.local(id.span))
        else {
            return;
        };
        let init = node
            .children
            .iter()
            .filter(|part| part.kind == "variableInitializer")
            .flat_map(|part| part.children.iter())
            .find(|part| part.kind == EXPRESSION);
        if let Some(init) = init {
            self.visit(init);
            let operand = self.operands.operand(init);
            self.out.push(NullEvent::write(variable, init, operand));
        } else {
            self.out.push(NullEvent::kill(variable));
        }
    }

    fn expression(&mut self, node: &'a SyntaxNode) {
        let parts = &node.children;
        let operator = if parts.len() == BINARY {
            text(&parts[1])
        } else {
            String::new()
        };
        if is_assignment(node) {
            self.assignment(node);
        } else if is_guarded(&operator, parts) {
            self.visit(&parts[0]);
            self.kill_guarded_writes(&parts[1..]);
        } else if let Some(compared) = self.operands.null_test(node) {
            self.out.push(NullEvent::compare(compared.variable, node));
        } else if operator == "." {
            self.member(node);
        } else if operator == "==" || operator == "!=" {
            parts.iter().for_each(|part| self.visit(part));
            let left = self.operands.argument(&parts[0]);
            let right = self.operands.argument(&parts[2]);
            self.out.push(NullEvent::equality(node, left, right));
        } else {
            self.other(node);
        }
    }

    /// The operands that may not run leave each local they assign with an unknown value.
    fn kill_guarded_writes(&mut self, guarded: &[SyntaxNode]) {
        let mut killed: Vec<Span> = Vec::new();
        for operand in guarded {
            for node in std::iter::once(operand).chain(descendants(operand)) {
                let local = is_assignment(node)
                    .then(|| node.children.first())
                    .flatten()
                    .and_then(|target| self.operands.local(target.span));
                if let Some(local) = local.filter(|local| !killed.contains(local)) {
                    killed.push(local);
                }
            }
        }
        self.out.extend(killed.into_iter().map(NullEvent::kill));
    }

    fn other(&mut self, node: &'a SyntaxNode) {
        let parts = &node.children;
        if parts.len() == INDEX && text(&parts[1]) == "[" {
            self.visit(&parts[0]);
            self.visit(&parts[2]);
            self.out.extend(self.operands.dereference(&parts[0], ""));
        } else if parts.len() == 1 && parts[0].kind == METHOD_CALL {
            self.called(node, &parts[0], method_name(&parts[0]));
        } else if is_creation(node) {
            self.called(node, &parts[1], "<init>".to_owned());
        } else {
            parts.iter().for_each(|part| self.visit(part));
        }
    }

    /// Visits the arguments of `holder` and adds the call `node` of `method`.
    fn called(&mut self, node: &'a SyntaxNode, holder: &'a SyntaxNode, method: String) {
        let args = arguments(holder);
        args.iter().for_each(|arg| self.visit(arg));
        let values = self.operands.arguments(&args);
        self.out.push(NullEvent::call(node, values, method.clone()));
        self.checked_not_null(&method, "", &args);
    }

    /// `Objects.requireNonNull(x...)` throws for null, so `x` is not null after it returns.
    fn checked_not_null(&mut self, method: &str, receiver: &str, args: &[&'a SyntaxNode]) {
        if method != "requireNonNull" || !matches!(receiver, "" | "Objects" | "java.util.Objects") {
            return;
        }
        if let Some(variable) = args.first().and_then(|a| self.operands.variable_of(a)) {
            let known = Operand {
                variable: None,
                is_null: false,
                non_null: true,
            };
            self.out.push(NullEvent::write(variable, args[0], known));
        }
    }

    fn member(&mut self, node: &'a SyntaxNode) {
        let parts = &node.children;
        self.visit(&parts[0]);
        let tail = &parts[2];
        if tail.kind != METHOD_CALL {
            self.out.extend(self.operands.dereference(&parts[0], ""));
            return;
        }
        let args = arguments(tail);
        args.iter().for_each(|arg| self.visit(arg));
        let name = method_name(tail);
        let closing = if name == "close" && args.is_empty() {
            name.as_str()
        } else {
            ""
        };
        self.out
            .extend(self.operands.dereference(&parts[0], closing));
        let values = self.operands.arguments(&args);
        self.out.push(NullEvent::call(node, values, name.clone()));
        self.checked_not_null(&name, &text(&parts[0]), &args);
        if name == "equals" && args.len() == 1 {
            let left = self.operands.argument(&parts[0]);
            let right = self.operands.argument(args[0]);
            self.out.push(NullEvent::equality(node, left, right));
        }
    }

    fn assignment(&mut self, node: &'a SyntaxNode) {
        let parts = &node.children;
        let (target, value) = (&parts[0], &parts[2]);
        let plain = text(&parts[1]) == "=";
        self.visit(value);
        let operand = self.operands.operand(value);
        if let Some(local) = self.operands.local(target.span) {
            self.out.push(if plain {
                NullEvent::write(local, value, operand)
            } else {
                NullEvent::kill(local)
            });
        } else if let Some(field) = field_name(target).filter(|_| plain) {
            self.out
                .push(NullEvent::valued(Kind::Store, node, operand, field));
        } else {
            self.visit(target);
        }
    }
}
