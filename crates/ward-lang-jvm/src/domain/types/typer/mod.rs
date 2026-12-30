//! Types every expression of a Java unit: the walk over declarations and statements, and the
//! variables in scope while it goes.
mod calls;
mod creators;
mod expr;
mod imports;
mod lambdas;
mod locals;
mod names;
mod operators;

use super::classes::Classes;
use super::hierarchy::Found;
use super::jtype::JType;
use super::model::{JvmClass, JvmField, JvmMethod};
use super::scope::TypeScope;
use super::source::{ClassDecl, UnitModel};
use super::syntax::{child, token};
use super::members::Member;
use super::written::Written;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{ConstantValue, FieldRef, Nullness};

/// The key of a span: its offsets.
pub(super) type Key = (usize, usize);

pub(super) fn key(span: &Span) -> Key {
    (span.start_offset(), span.end_offset())
}

/// What typing an expression found out.
#[derive(Clone, Default)]
pub(super) struct Typed {
    pub ty: Option<JType>,
    pub call: Option<Found<JvmMethod>>,
    /// Whether the call needs the array passed as its variadic argument.
    pub varargs_array_needed: bool,
    pub constant: Option<ConstantValue>,
    /// The class the expression names, as the qualifier of a static call does.
    pub named: Option<JType>,
    /// The package prefix the expression names.
    pub package: Option<String>,
    /// What the Kotlin typer knows of the nullness of the expression; none for Java.
    pub nullness: Option<Nullness>,
    /// The type a lambda or a method reference returns, when it could be told.
    pub result: Option<JType>,
    /// The field a name or a field access reads.
    pub field: Option<Arc<FieldRef>>,
}

impl Typed {
    pub(super) fn of(ty: JType) -> Self {
        Self { ty: Some(ty), ..Self::default() }
    }

    pub(super) fn maybe(ty: Option<JType>) -> Self {
        Self { ty, ..Self::default() }
    }

    pub(super) fn naming(ty: JType) -> Self {
        Self { named: Some(ty), ..Self::default() }
    }

    pub(super) fn with_constant(mut self, value: Option<ConstantValue>) -> Self {
        self.constant = value;
        self
    }

    pub(super) fn with_nullness(mut self, value: Nullness) -> Self {
        self.nullness = Some(value);
        self
    }

    pub(super) fn with_call(mut self, call: Found<JvmMethod>) -> Self {
        self.call = Some(call);
        self
    }
}

/// What a declaration node stands for.
#[derive(Clone, Default)]
pub(super) struct DeclInfo {
    pub class: Option<Arc<JvmClass>>,
    pub method: Option<JvmMethod>,
    pub field: Option<JvmField>,
    pub owner: Option<Arc<JvmClass>>,
    /// The annotations of the enclosing declarations and the package: the scopes in force.
    pub scopes: Vec<String>,
}

type Frame = HashMap<String, Option<JType>>;

/// The state of typing one unit.
pub(super) struct Typer {
    pub classes: Classes,
    pub scope: TypeScope,
    frames: Vec<Frame>,
    returns: Vec<Vec<Option<JType>>>,
    yields: Vec<Vec<Option<JType>>>,
    pub expressions: HashMap<Key, Typed>,
    pub declarations: HashMap<Key, DeclInfo>,
    annotations: Vec<String>,
    /// The classes of the unit that write a type in a bound that does not resolve, so their class
    /// entries, which drop it, do not say what the bound is.
    unread_bounds: HashSet<String>,
}

/// Running the typer over classes and members.
impl Typer {
    pub(super) fn new(classes: Classes, scope: TypeScope, package_annotations: Vec<String>) -> Self {
        Self {
            classes,
            scope,
            frames: vec![Frame::new()],
            returns: Vec::new(),
            yields: Vec::new(),
            expressions: HashMap::new(),
            declarations: HashMap::new(),
            annotations: package_annotations,
            unread_bounds: HashSet::new(),
        }
    }

    /// Types the whole unit.
    pub(super) fn run(&mut self, model: &UnitModel<'_>) {
        model.classes.iter().for_each(|class| self.visit_class(class));
    }

    fn visit_class(&mut self, decl: &ClassDecl<'_>) {
        let class = self.classes.find(&decl.class.name);
        let info = DeclInfo { class, scopes: self.annotations.clone(), ..DeclInfo::default() };
        self.declare(decl.outer, &info);
        self.declare(decl.node, &info);
        let saved = std::mem::replace(&mut self.scope, decl.scope.clone());
        let outer = self.annotations.clone();
        self.annotations = decl.class.annotations.iter().chain(&outer).cloned().collect();
        self.note_header_types(decl.node);
        self.note_bounds(decl.node, &decl.class.name);
        decl.members.iter().for_each(|member| self.visit_member(member, decl));
        decl.nested.iter().for_each(|inner| self.visit_class(inner));
        self.annotations = outer;
        self.scope = saved;
    }

    fn visit_member(&mut self, member: &Member<'_>, owner: &ClassDecl<'_>) {
        let saved = std::mem::replace(&mut self.scope, member.scope.clone());
        if let Some(wrapper) = member.wrapper {
            self.note_bounds(wrapper, &owner.class.name);
        }
        if member.method.is_some() || !member.fields.is_empty() {
            let info = DeclInfo {
                method: member.method.clone(),
                field: member.fields.first().cloned(),
                owner: self.classes.find(&owner.class.name),
                scopes: self.annotations.clone(),
                class: None,
            };
            self.declare(member.outer, &info);
            self.declare(member.node, &info);
            if let Some(wrapper) = member.wrapper {
                self.declare(wrapper, &info);
            }
        }
        self.frames.push(member.params.iter().map(|v| (v.name.clone(), v.ty.clone())).collect());
        if let Some(body) = member.body {
            self.walk(body);
        }
        self.frames.pop();
        self.note_types(member.outer);
        self.scope = saved;
    }

    /// Notes `class` when a type written in a bound of the type parameters of `declaration` does
    /// not resolve.
    fn note_bounds(&mut self, declaration: &SyntaxNode, class: &str) {
        let parameters = declaration.children.iter().filter(|c| c.kind == "typeParameters");
        let mut pending: Vec<&SyntaxNode> = parameters.collect();
        while let Some(node) = pending.pop() {
            if node.kind == "typeType" && self.written(node).is_none() {
                self.unread_bounds.insert(class.to_owned());
                return;
            }
            pending.extend(&node.children);
        }
    }

    /// Whether `class`, a class of the unit, or one around it writes a bound that does not resolve.
    pub(super) fn has_unread_bound(&self, class: &str) -> bool {
        let outer = std::iter::successors(Some(class), |name| name.rsplit_once('$').map(|(outer, _)| outer));
        outer.into_iter().any(|name| self.unread_bounds.contains(name))
    }

    /// Records the type every `typeType` under `node` writes, after the expressions, so a
    /// declared type is a fact of its own span (rules ask for the type a declaration names).
    fn note_types(&mut self, node: &SyntaxNode) {
        if node.kind == "typeType" {
            let typed = Typed::maybe(self.written(node));
            self.record(node, &typed);
        }
        node.children.iter().for_each(|part| self.note_types(part));
    }

    /// Records the types a class header names (`extends`, `implements`, `permits`), in the scope
    /// of the class, so a rule can ask for the shape of a superclass where it is written.
    fn note_header_types(&mut self, class: &SyntaxNode) {
        for part in class.children.iter().filter(|part| matches!(part.kind.as_str(), "typeType" | "typeList")) {
            self.note_types(part);
        }
    }

    pub(super) fn finish_yields(&mut self) -> Vec<Option<JType>> {
        self.yields.pop().unwrap_or_default()
    }

    pub(super) fn site_self(&self) -> Option<JType> {
        self.scope.enclosing().first().map(|owner| self.classes.self_type(owner))
    }
}

/// Variables and the names of types.
impl Typer {
    pub(super) fn declare(&mut self, node: &SyntaxNode, info: &DeclInfo) {
        self.declarations.entry(key(&node.span)).or_insert_with(|| info.clone());
    }

    pub(super) fn record(&mut self, node: &SyntaxNode, typed: &Typed) {
        self.expressions.entry(key(&node.span)).or_insert_with(|| typed.clone());
    }

    pub(super) fn declare_variable(&mut self, name: String, ty: Option<JType>) {
        if let Some(frame) = self.frames.last_mut() {
            frame.insert(name, ty);
        }
    }

    pub(super) fn variable(&self, name: &str) -> Option<&Option<JType>> {
        self.frames.iter().rev().find_map(|frame| frame.get(name))
    }

    /// Reads the type a `typeType` node writes in the current scope.
    pub(super) fn written(&self, node: &SyntaxNode) -> Option<JType> {
        let exists = |name: &str| self.classes.exists(name);
        Written { scope: &self.scope, exists: &exists }.ty(node)
    }

    /// The binary name of the written segments in the current scope.
    pub(super) fn binary_name(&self, segments: &[&str]) -> Option<String> {
        let exists = |name: &str| self.classes.exists(name);
        self.scope.resolve(&exists, segments)
    }
}

/// Walking statements and keeping the frames.
impl Typer {
    pub(super) fn walk_children(&mut self, node: &SyntaxNode) {
        node.children.iter().for_each(|part| self.walk(part));
    }

    /// Types the expressions in `node` and records the variables it declares.
    pub(super) fn walk(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "expression" => {
                self.expression(node, None);
            }
            "lambdaExpression" => {
                self.lambda(node, None);
            }
            "pattern" | "switchLabel" => {
                self.declare_pattern(node);
                self.walk_children(node);
            }
            "variableDeclarator" => self.declarator(node),
            "localVariableDeclaration" => self.local(node),
            "enhancedForControl" => self.for_each(node),
            "catchClause" => self.catch_clause(node),
            "resource" => self.resource(node),
            "statement" => self.statement(node),
            "block" => self.framed(node),
            _ => self.walk_children(node),
        }
    }

    fn framed(&mut self, node: &SyntaxNode) {
        self.frames_push();
        self.walk_children(node);
        self.frames_pop();
    }

    fn statement(&mut self, node: &SyntaxNode) {
        let word = node.children.first().map_or("", |first| token(first));
        let value = child(node, "expression");
        if let (Some(value), true) = (value, matches!(word, "return" | "yield")) {
            let ty = self.expression(value, None).ty;
            let stack = if word == "yield" { self.yields.last_mut() } else { self.returns.last_mut() };
            if let Some(results) = stack {
                results.push(ty);
                return;
            }
        }
        self.framed(node);
    }

    /// Types `body` and returns the types of its `return` statements.
    pub(super) fn collecting_returns(&mut self, body: &SyntaxNode) -> Vec<Option<JType>> {
        self.returns.push(Vec::new());
        self.walk(body);
        self.returns.pop().unwrap_or_default()
    }

    pub(super) fn collecting_yields(&mut self) {
        self.yields.push(Vec::new());
    }

    pub(super) fn frames_push(&mut self) {
        self.frames.push(Frame::new());
    }

    pub(super) fn frames_pop(&mut self) {
        self.frames.pop();
    }
}
