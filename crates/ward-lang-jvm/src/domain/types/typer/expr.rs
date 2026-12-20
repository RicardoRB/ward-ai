//! Types an expression by its shape and hands each form to the code that knows it.
use crate::domain::tree_shapes::{ASSIGNMENT_PARTS, INDEX_PARTS, MEMBER_ACCESS_PARTS, PARENTHESIZED_PARTS, TERNARY_PARTS};
use super::{Typed, Typer};
use crate::domain::types::jtype::JType;
use crate::domain::types::literals;
use crate::domain::types::syntax::{child, text, token};
use ward_analysis_api::domain::ir::SyntaxNode;

const ASSIGNMENTS: [&str; 12] = ["=", "+=", "-=", "*=", "/=", "&=", "|=", "^=", ">>=", ">>>=", "<<=", "%="];
const PREFIX: [&str; 6] = ["+", "-", "++", "--", "~", "!"];

impl Typer {
    /// Types `node`, an `expression`, and everything inside it.
    pub(in crate::domain::types) fn expression(&mut self, node: &SyntaxNode, target: Option<&JType>) -> Typed {
        let typed = self.dispatch(node, target);
        self.record(node, &typed);
        typed
    }

    fn dispatch(&mut self, node: &SyntaxNode, target: Option<&JType>) -> Typed {
        let parts = &node.children;
        let Some(first) = parts.first() else { return Typed::default() };
        if parts.len() == 1 {
            return self.single(first, target);
        }
        if first.kind == "expression" {
            return self.with_left(parts, target);
        }
        let lead = token(first);
        match lead {
            "new" => parts.get(1).map_or_else(Typed::default, |creator| self.creator(creator, target)),
            "(" => self.cast(node),
            _ if PREFIX.contains(&lead) && parts.len() == 2 => {
                let operand = self.expression(&parts[1], None);
                Self::unary(lead, &operand)
            }
            _ => {
                self.walk_children(node);
                Typed::default()
            }
        }
    }

    fn single(&mut self, part: &SyntaxNode, target: Option<&JType>) -> Typed {
        match part.kind.as_str() {
            "primary" => self.primary(part),
            "methodCall" => self.unqualified_call(part),
            "lambdaExpression" => self.lambda(part, target),
            "switchExpression" => self.switch_expression(part),
            _ => {
                self.walk_children(part);
                Typed::default()
            }
        }
    }

    fn with_left(&mut self, parts: &[SyntaxNode], target: Option<&JType>) -> Typed {
        let operator = token(&parts[1]);
        if operator == "." {
            return self.member(parts);
        }
        if operator == "[" && parts.len() == INDEX_PARTS {
            return self.index(parts);
        }
        if operator == "::" {
            let qualifier = self.expression(&parts[0], None);
            let result = parts.get(2).and_then(|name| self.reference_result(&qualifier, &text(name)));
            return Typed { result, ..Typed::maybe(target.cloned()) };
        }
        if parts.len() == 2 {
            return self.expression(&parts[0], None);
        }
        self.infix(parts, operator, target)
    }

    fn infix(&mut self, parts: &[SyntaxNode], operator: &str, target: Option<&JType>) -> Typed {
        if operator == "instanceof" {
            self.expression(&parts[0], None);
            self.instance_of(&parts[2]);
            return Typed::of(JType::primitive("boolean"));
        }
        if operator == "?" && parts.len() == TERNARY_PARTS {
            return self.ternary(parts, target);
        }
        if ASSIGNMENTS.contains(&operator) && parts.len() == ASSIGNMENT_PARTS {
            let left = self.expression(&parts[0], None);
            self.expression(&parts[2], left.ty.as_ref());
            return Typed::maybe(left.ty);
        }
        self.binary(parts)
    }

    fn primary(&mut self, node: &SyntaxNode) -> Typed {
        let parts = &node.children;
        let Some(first) = parts.first() else { return Typed::default() };
        if parts.len() == 1 {
            return self.simple_primary(first);
        }
        if parts.len() == PARENTHESIZED_PARTS && token(first) == "(" {
            return self.expression(&parts[1], None);
        }
        if parts.len() == MEMBER_ACCESS_PARTS && token(&parts[2]) == "class" {
            return self.class_literal(&parts[0]);
        }
        self.walk_children(node);
        Typed::default()
    }

    fn simple_primary(&mut self, first: &SyntaxNode) -> Typed {
        match first.kind.as_str() {
            "literal" => literals::of(first)
                .map(|literal| Typed::of(literal.ty).with_constant(literal.value))
                .unwrap_or_default(),
            "identifier" => self.name(first),
            _ => match token(first) {
                "this" => Typed::maybe(self.site_self()),
                "super" => self.super_type(),
                _ => Typed::default(),
            },
        }
    }

    fn class_literal(&mut self, written: &SyntaxNode) -> Typed {
        let found = child(written, "typeType").and_then(|node| self.written(node));
        found
            .map(|ty| Typed::of(JType::Class { name: "java.lang.Class".to_owned(), args: vec![ty.boxed()] }))
            .unwrap_or_default()
    }

    fn super_type(&self) -> Typed {
        let owner = self.scope.enclosing().first().and_then(|name| self.classes.find(name));
        Typed::maybe(owner.and_then(|class| class.superclass.clone()))
    }
}
