//! Types the expressions of a Kotlin unit that resolve to declared types, as 0.12.x
//! `KotlinTyper` does: literals, names, property reads, constructor calls and calls of methods whose
//! parameters and results have declared types. Lambdas, extension functions and flow typing stay
//! unknown. Only the bodies of classes are walked.
use super::model::UnitModel;
use super::names;
use super::signatures::spells;
use super::nullness::{self, State};
use crate::domain::types::jtype::JType;
use crate::domain::types::syntax::{child, children, text};
use crate::domain::types::typer::{DeclInfo, Typed, Typer};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, BindingKind, UnitScopes};

const SIMPLE: &str = "simpleIdentifier";
const EXPRESSION: &str = "expression";
const VARIABLE: &str = "variableDeclaration";
const TYPE: &str = "type";

/// The state of typing one Kotlin unit.
pub(super) struct KotlinTyper {
    pub typer: Typer,
    /// What each name use resolves to, by the start of the use.
    references: HashMap<usize, Binding>,
    /// The type of each variable, by the start of its declared name.
    variables: HashMap<usize, Option<JType>>,
    pub nullness: State,
}

/// Running the typer and tracking variables.
impl KotlinTyper {
    pub(super) fn new(typer: Typer, scopes: &UnitScopes) -> Self {
        let mut references = HashMap::new();
        for reference in scopes.references() {
            if let Some(binding) = &reference.resolved {
                references.entry(reference.span.start_offset()).or_insert_with(|| binding.clone());
            }
        }
        Self { typer, references, variables: HashMap::new(), nullness: State::default() }
    }

    /// Records the class that each extension at the top level of the file writes as its receiver,
    /// for the rules that ask what its members are. A type parameter or a type that does not
    /// resolve records nothing.
    pub(super) fn note_receivers(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            match part.kind.as_str() {
                "functionDeclaration" | "propertyDeclaration" => self.note_receiver(part),
                "kotlinFile" | "topLevelObject" => self.note_receivers(part),
                _ => {}
            }
        }
    }

    fn note_receiver(&mut self, declaration: &SyntaxNode) {
        let Some(dot) = declaration.children.iter().position(|part| spells(part, ".")) else { return };
        let Some(user) = declaration.children[..dot].last().and_then(names::user_type) else { return };
        if let Some(ty @ JType::Class { .. }) = self.written(user) {
            self.typer.record(user, &Typed::of(ty));
        }
    }

    /// Types the classes of the unit and gives back what typing found.
    pub(super) fn run(mut self, model: &UnitModel<'_>) -> Typer {
        for declared in &model.classes {
            let info = DeclInfo { class: self.typer.classes.find(&declared.class.name), ..DeclInfo::default() };
            self.typer.declare(declared.node, &info);
            self.typer.scope = declared.scope.clone();
            let parameters = child(declared.node, "primaryConstructor").and_then(|ctor| child(ctor, "classParameters"));
            parameters.into_iter().flat_map(|list| children(list, "classParameter")).for_each(|parameter| self.declare(parameter));
            declared.members.iter().filter(|member| member.kind == "propertyDeclaration").for_each(|property| self.declare_written(property));
            self.walk(declared.node);
        }
        self.typer
    }

    /// The type a `type` node writes in the current scope.
    pub(super) fn written(&self, node: &SyntaxNode) -> Option<JType> {
        let exists = |name: &str| self.typer.classes.exists(name);
        names::written(node, &self.typer.scope, &exists)
    }

    /// The binding the name at `identifier` resolves to.
    pub(super) fn binding(&self, identifier: &SyntaxNode) -> Option<&Binding> {
        self.references.get(&identifier.span.start_offset())
    }

    /// Whether a variable was declared at the binding, and its type.
    pub(super) fn variable_at(&self, binding: &Binding) -> Option<&Option<JType>> {
        self.variables.get(&binding.declaration.start_offset())
    }

    fn variable(&mut self, identifier: &SyntaxNode, ty: Option<JType>) {
        self.variables.insert(identifier.span.start_offset(), ty);
    }

    fn declare(&mut self, holder: &SyntaxNode) {
        let written = child(holder, TYPE);
        let resolved = written.and_then(|ty| self.written(ty));
        if let Some(name) = child(holder, SIMPLE) {
            self.nullness.remember(name, nullness::written(written, resolved.as_ref()));
            self.variable(name, resolved);
        }
    }

    /// Types a class property with a written type; the property walk types the rest.
    fn declare_written(&mut self, property: &SyntaxNode) {
        let Some(variable) = child(property, VARIABLE) else { return };
        let written = child(variable, TYPE);
        let Some(ty) = written.and_then(|node| self.written(node)) else { return };
        if let Some(name) = child(variable, SIMPLE) {
            self.nullness.remember(name, nullness::property(property, written, Some(&ty), false));
            self.variable(name, Some(ty));
        }
    }
}

/// Walking the declarations.
impl KotlinTyper {
    pub(super) fn walk(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            EXPRESSION => {
                self.expr(node);
            }
            "propertyDeclaration" => self.property(node),
            "functionDeclaration" => self.function(node),
            "forExpression" => self.for_loop(node),
            "catchBlock" => {
                self.record_catch_type(node);
                node.children.iter().for_each(|part| self.walk(part));
            }
            _ => node.children.iter().for_each(|part| self.walk(part)),
        }
    }

    fn property(&mut self, node: &SyntaxNode) {
        let value = child(node, EXPRESSION);
        let initial = value.map(|found| self.expr(found)).unwrap_or_default();
        let variable = child(node, VARIABLE);
        let written_node = variable.and_then(|found| child(found, TYPE));
        let written = written_node.and_then(|ty| self.written(ty));
        let literal = value.is_some_and(nullness::is_literal);
        if let Some(name) = variable.and_then(|found| child(found, SIMPLE)) {
            self.nullness.remember(name, nullness::property(node, written_node, written.as_ref(), literal));
            let ty = written.or_else(|| initial.ty.filter(|ty| !ty.is_null()));
            self.variable(name, ty);
        }
    }

    fn function(&mut self, node: &SyntaxNode) {
        let lists = children(node, "functionValueParameters");
        let holders = lists.into_iter().flat_map(|list| children(list, "functionValueParameter"));
        holders.filter_map(|holder| child(holder, "parameter")).for_each(|parameter| self.declare(parameter));
        let outer = self.nullness.enter(node);
        children(node, "functionBody").into_iter().for_each(|body| self.walk(body));
        self.nullness.restore(outer);
    }

    fn for_loop(&mut self, node: &SyntaxNode) {
        let iterable = child(node, EXPRESSION).map(|found| self.expr(found)).unwrap_or_default();
        if let Some(name) = child(node, VARIABLE).and_then(|variable| child(variable, SIMPLE)) {
            let element = self.element(iterable.ty.as_ref());
            self.variable(name, element);
        }
        children(node, "controlStructureBody").into_iter().for_each(|body| self.walk(body));
    }

    fn element(&self, iterable: Option<&JType>) -> Option<JType> {
        match iterable? {
            JType::Array(component) => Some(component.as_ref().clone()),
            site @ JType::Class { .. } => match self.typer.classes.as_super(site, "java.lang.Iterable")? {
                JType::Class { args, .. } if args.len() == 1 => args.into_iter().next(),
                _ => None,
            },
            _ => None,
        }
    }

    /// Records the class the exception type of a catch clause names.
    fn record_catch_type(&mut self, catch_block: &SyntaxNode) {
        let Some(user) = child(catch_block, "userType") else { return };
        let names: Vec<String> = children(user, "simpleUserType").into_iter().map(|simple| text(child(simple, SIMPLE).unwrap_or(simple))).collect();
        let exists = |name: &str| self.typer.classes.exists(name);
        if let Some(ty) = names::named(&names, Vec::new(), false, &self.typer.scope, &exists) {
            self.typer.record(user, &Typed::of(ty));
        }
    }
}

/// Whether the binding names a value, not a type, an import or a function.
pub(super) const fn is_value(binding: &Binding) -> bool {
    matches!(binding.kind, BindingKind::Variable | BindingKind::Parameter | BindingKind::Constant)
}
