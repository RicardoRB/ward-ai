//! Walks a Rust syntax tree and records its scopes: it dispatches on the kind of a node, opens and
//! counts scopes, and knows how far a `let` reaches (to the end of the innermost block or condition
//! body that holds it).
use crate::domain::trees::{is_token, leaf, name};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess, ScopeBuilder, ScopeKind};

/// Nodes that hold no name the scopes need: attributes, visibility, labels and literals.
const SKIPPED: [&str; 10] = [
    "outerAttribute",
    "innerAttribute",
    "visibility",
    "abi",
    "lifetime",
    "useDeclaration",
    "externCrate",
    "loopLabel",
    "literalExpression",
    "comment",
];
/// Items that are a scope of their own, which holds their generic parameters.
const SCOPED_ITEMS: [&str; 11] = [
    "function_",
    "structStruct",
    "tupleStruct",
    "enumeration",
    "union_",
    "trait_",
    "inherentImpl",
    "traitImpl",
    "typeAlias",
    "constantItem",
    "staticItem",
];
const ARM_SPAN: usize = 2;
const OPERATION: usize = 3;
const AFTER_OPERATOR: usize = 2;
const SEPARATOR: &str = "'::'";

pub(super) struct Walk {
    pub(super) builder: ScopeBuilder,
    reach: Vec<Span>,
    depth: usize,
}

impl Walk {
    pub(super) fn new(builder: ScopeBuilder) -> Self {
        Self {
            builder,
            reach: Vec::new(),
            depth: 0,
        }
    }

    /// Visits `node` and everything under it.
    pub(super) fn visit(&mut self, node: &SyntaxNode) {
        let kind = node.kind.as_str();
        if SKIPPED.contains(&kind) {
            return;
        }
        if SCOPED_ITEMS.contains(&kind) {
            return self.scoped(node, ScopeKind::Function);
        }
        match kind {
            "crate" => self.crate_root(node),
            "module" => self.inline_module(node),
            "genericParams" => self.generic_params(node),
            "selfParam" => self.self_param(node),
            "functionParamPattern" | "closureParam" => self.parameter(node),
            "pathInExpression" => self.path(node, "pathExprSegment"),
            "typePath" => self.path(node, "typePathSegment"),
            "genericArgsBinding" => self.visit_except(node, |c| c.kind == "identifier"),
            "macroInvocation" | "macroInvocationSemi" | "macroRulesDefinition" => {
                self.invocation(node);
            }
            "blockExpression" => self.block(node),
            "letStatement" => self.let_statement(node),
            "ifExpression" | "predicateLoopExpression" => self.conditional(node),
            "iteratorLoopExpression" => self.for_loop(node),
            "matchArms" => self.match_arms(node),
            "closureExpression" => self.scoped(node, ScopeKind::Lambda),
            "expression" => self.expression(node),
            "structExprField" | "enumExprField" => self.field_init(node),
            _ => self.generic(node),
        }
    }

    /// Visits the children of `node` in order.
    pub(super) fn generic(&mut self, node: &SyntaxNode) {
        node.children.iter().for_each(|c| self.visit(c));
    }

    fn visit_except(&mut self, node: &SyntaxNode, skip: impl Fn(&SyntaxNode) -> bool) {
        node.children
            .iter()
            .filter(|c| !skip(c))
            .for_each(|c| self.visit(c));
    }

    fn expression(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let Some(first) = parts.first() else {
            return;
        };
        if is_token(first, "'let'") {
            self.let_condition(node);
        } else if parts.len() == OPERATION && is_token(&parts[1], "'='") {
            self.assignment(parts, false);
        } else if parts.len() == OPERATION && parts[1].kind == "compoundAssignOperator" {
            self.assignment(parts, true);
        } else if parts.len() >= OPERATION && is_token(&parts[1], "'.'") {
            self.member(parts);
        } else {
            self.generic(node);
        }
    }
}

/// Opening and closing scopes.
impl Walk {
    fn open(&mut self, kind: ScopeKind, span: Span) {
        self.depth += 1;
        self.builder.open(kind, span);
    }

    fn close_to(&mut self, target: usize) {
        while self.depth > target {
            self.builder.close();
            self.depth -= 1;
        }
    }

    /// Opens a scope that starts where `done` ends and reaches the end of the region.
    pub(super) fn open_after(&mut self, done: Span) {
        let end = self.reach.last().copied().unwrap_or(done);
        let to = if end.end_offset() >= done.end_offset() {
            end
        } else {
            done
        };
        let span = Span::new(
            done.end_line(),
            done.end_column(),
            to.end_line(),
            to.end_column(),
            done.end_offset(),
            to.end_offset(),
        )
        .unwrap_or(done);
        self.open(ScopeKind::Block, span);
    }

    fn crate_root(&mut self, node: &SyntaxNode) {
        self.declare_all(node.children_of("item"));
        self.generic(node);
    }

    fn inline_module(&mut self, node: &SyntaxNode) {
        let depth = self.depth;
        self.open(ScopeKind::Block, node.span);
        self.declare_all(node.children_of("item"));
        self.generic(node);
        self.close_to(depth);
    }

    /// An item with a scope of its own. A type or a constant has a function-kind scope too, so
    /// that a use of a later item from its signature is not a use before declaration.
    fn scoped(&mut self, node: &SyntaxNode, kind: ScopeKind) {
        let depth = self.depth;
        self.open(kind, node.span);
        self.generic(node);
        self.close_to(depth);
    }
}

/// Declaring generics, parameters and bindings.
impl Walk {
    fn generic_params(&mut self, node: &SyntaxNode) {
        for parameter in node.children_of("genericParam") {
            for each in parameter
                .children
                .iter()
                .filter(|c| c.kind == "typeParam" || c.kind == "constParam")
            {
                let identifier = each.child("identifier");
                if let Some(identifier) = identifier {
                    let kind = if each.kind == "constParam" {
                        BindingKind::Parameter
                    } else {
                        BindingKind::Type
                    };
                    self.builder
                        .declare(&name(identifier), kind, identifier.span, BTreeSet::new());
                }
                self.visit_except(each, |c| identifier.is_some_and(|i| std::ptr::eq(c, i)));
            }
        }
    }

    fn self_param(&mut self, node: &SyntaxNode) {
        if let Some(own) = leaf(node, "'self'") {
            self.builder
                .declare("self", BindingKind::Parameter, own.span, BTreeSet::new());
        }
        self.generic(node);
    }

    fn path(&mut self, node: &SyntaxNode, segment_kind: &str) {
        let rooted = node.children.first().is_some_and(|c| is_token(c, SEPARATOR));
        let segments: Vec<&SyntaxNode> = node.children_of(segment_kind).collect();
        if !rooted
            && let Some(first) = segments.first().and_then(|s| s.child("pathIdentSegment"))
        {
            if let Some(identifier) = first.child("identifier") {
                self.builder
                    .reference(&name(identifier), identifier.span, ReferenceAccess::Read);
            } else if let Some(own) = first.child("'self'") {
                self.builder.reference("self", own.span, ReferenceAccess::Read);
            }
        }
        for segment in segments {
            self.visit_except(segment, |c| c.kind == "pathIdentSegment" || c.kind == SEPARATOR);
        }
    }

    fn let_statement(&mut self, node: &SyntaxNode) {
        let pattern = node.child("patternNoTopAlt");
        self.visit_except(node, |c| pattern.is_some_and(|p| std::ptr::eq(c, p)));
        if let Some(pattern) = pattern {
            let initialized = node.children.iter().any(|c| is_token(c, "'='"));
            self.open_after(node.span);
            self.bind(pattern, BindingKind::Constant, initialized, silences_unused(node));
        }
    }

    fn let_condition(&mut self, node: &SyntaxNode) {
        let Some(value) = node.children.last() else {
            return;
        };
        self.visit(value);
        self.open_after(value.span);
        if let Some(pattern) = node.child("pattern") {
            self.bind(pattern, BindingKind::Constant, true, false);
        }
    }
}

/// Blocks, branches, loops, assignments and members.
impl Walk {
    fn block(&mut self, node: &SyntaxNode) {
        let depth = self.depth;
        self.open(ScopeKind::Block, node.span);
        self.reach.push(node.span);
        if let Some(statements) = node.child("statements") {
            self.declare_all(statements.children_of("statement").filter_map(|s| s.child("item")));
        }
        self.generic(node);
        self.reach.pop();
        self.close_to(depth);
    }

    fn conditional(&mut self, node: &SyntaxNode) {
        let depth = self.depth;
        let split = node
            .children
            .iter()
            .position(|c| is_token(c, "'else'"))
            .unwrap_or(node.children.len());
        let body = node.child("blockExpression").map_or(node.span, |b| b.span);
        self.reach.push(body);
        node.children[..split].iter().for_each(|c| self.visit(c));
        self.reach.pop();
        self.close_to(depth);
        node.children[split..].iter().for_each(|c| self.visit(c));
    }

    fn for_loop(&mut self, node: &SyntaxNode) {
        let depth = self.depth;
        if let Some(iterable) = node.child("expression") {
            self.visit(iterable);
        }
        self.open(ScopeKind::Block, node.span);
        if let Some(pattern) = node.child("pattern") {
            self.bind(pattern, BindingKind::Constant, true, false);
        }
        if let Some(body) = node.child("blockExpression") {
            self.visit(body);
        }
        self.close_to(depth);
    }

    fn match_arms(&mut self, node: &SyntaxNode) {
        let depth = self.depth;
        let parts = &node.children;
        for (index, part) in parts.iter().enumerate() {
            if part.kind == "matchArm" {
                self.close_to(depth);
                let last = &parts[(index + ARM_SPAN).min(parts.len() - 1)];
                self.open(ScopeKind::Block, part.span.through(last.span));
                let pattern = part.child("pattern");
                if let Some(pattern) = pattern {
                    self.bind(pattern, BindingKind::Constant, true, false);
                }
                self.visit_except(part, |c| pattern.is_some_and(|p| std::ptr::eq(c, p)));
            } else {
                self.visit(part);
            }
        }
        self.close_to(depth);
    }

    fn assignment(&mut self, parts: &[SyntaxNode], compound: bool) {
        self.visit(&parts[AFTER_OPERATOR]);
        let Some(identifier) = plain_name(&parts[0]) else {
            return self.visit(&parts[0]);
        };
        let text = name(identifier);
        if compound {
            self.builder
                .reference(&text, identifier.span, ReferenceAccess::Read);
        }
        self.builder
            .reference(&text, identifier.span, ReferenceAccess::Write);
    }

    fn member(&mut self, parts: &[SyntaxNode]) {
        self.visit(&parts[0]);
        for part in &parts[AFTER_OPERATOR..] {
            if part.kind == "pathExprSegment" {
                part.children_of("genericArgs").for_each(|c| self.visit(c));
            } else if !(part.kind == "identifier"
                || part.kind == "tupleIndex"
                || is_token(part, "'await'"))
            {
                self.visit(part);
            }
        }
    }

    fn field_init(&mut self, node: &SyntaxNode) {
        let explicit = node.children.iter().any(|c| is_token(c, "':'"));
        for part in &node.children {
            if part.kind == "identifier" {
                if !explicit {
                    self.builder
                        .reference(&name(part), part.span, ReferenceAccess::Read);
                }
            } else if part.kind != "tupleIndex" {
                self.visit(part);
            }
        }
    }
}

/// The name an assignment target spells when it is one plain identifier.
fn plain_name(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let [only] = expression.children.as_slice() else {
        return None;
    };
    let path = only.child("pathInExpression")?;
    let [segment] = path.children.as_slice() else {
        return None;
    };
    segment.child("pathIdentSegment")?.child("identifier")
}

/// Whether an attribute of `node` gates it on a configuration or allows unused code.
pub(super) fn silences_unused(node: &SyntaxNode) -> bool {
    node.children_of("outerAttribute")
        .map(crate::domain::trees::text)
        .any(|text| {
            text.starts_with("#[cfg(")
                || (text.starts_with("#[allow(") || text.starts_with("#[expect("))
                && (text.contains("unused") || text.contains("dead_code"))
        })
}
