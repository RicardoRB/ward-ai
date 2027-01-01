//! The facts of one span, as 0.12.x `FactBuilder`, `ExpressionFacts` and `DeclarationFacts` give
//! them: each kind asked for is taken from the first node at the span that has it.

use super::exprs::{self, SINGLE, token};
use super::members::Found;
use super::model::{Decl, DeclKind, Sig, TsType};
use super::program::{Located, Sym};
use super::read::decorators;
use super::refs::{bases, constant, declaration_of, declared_members, object_members, shape_of, sym_of_type, target, type_ref};
use super::tree::{child, has_token, parts, text, variable_name};
use super::takes_any::Takes;
use super::typer::{Call, Typer};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, MoreFacts, SpanFacts, TypeMembers, TypeRef, TypeShape};

const CLASS: &str = "classDeclaration";
const CLASS_ELEMENT: &str = "classElement";
const MEMBER: &str = "propertyMemberDeclaration";
const DECORATORS: &str = "decoratorList";

/// Builds the facts of the spans of one unit.
pub struct FactBuilder<'t> {
    typer: &'t Typer<'t>,
    path: &'t str,
    members: DeclaredMembers,
}

/// The members of each declaration asked about, by the declaration and the scope it is seen in.
type DeclaredMembers = RefCell<HashMap<*const Decl, Vec<(Located, Option<Arc<TypeMembers>>)>>>;

fn first<'t, T>(nodes: &[&'t SyntaxNode], fact: impl Fn(&'t SyntaxNode) -> Option<T>) -> Option<T> {
    nodes.iter().find_map(|node| fact(node))
}

fn first_list<'t, T>(nodes: &[&'t SyntaxNode], facts: impl Fn(&'t SyntaxNode) -> Vec<T>) -> Vec<T> {
    nodes.iter().map(|node| facts(node)).find(|found| !found.is_empty()).unwrap_or_default()
}

impl<'t> FactBuilder<'t> {
    pub fn new(typer: &'t Typer<'t>, path: &'t str) -> Self {
        Self { typer, path, members: RefCell::default() }
    }

    /// The facts of `kinds` at `span`, none when there are none.
    pub fn at(&self, span: &Span, kinds: &BTreeSet<FactKind>) -> Option<SpanFacts> {
        let nodes = self.typer.model.nodes_at(span);
        let asked = |kind| kinds.contains(&kind);
        let ty = if asked(FactKind::Type) { first(nodes, |node| self.type_fact(node)) } else { None };
        let shape = if asked(FactKind::Shape) { first(nodes, |node| self.shape(node)).or_else(|| first(nodes, |node| self.shape_of_type(node))) } else { None };
        let call = if asked(FactKind::Call) { first(nodes, |node| self.call(node)) } else { None };
        let members = if asked(FactKind::Members) { first(nodes, |node| self.expression(node).and_then(|ty| self.members(&ty))) } else { None };
        let constant_value = if asked(FactKind::Constant) { first(nodes, |node| self.expression(node).and_then(|ty| constant(&ty))) } else { None };
        let annotations = if asked(FactKind::Annotations) { first_list(nodes, |node| self.decorators(node)) } else { Vec::new() };
        let scopes = match (annotations.is_empty(), nodes.last()) {
            (false, Some(last)) => self.enclosing(last),
            _ => Vec::new(),
        };
        let overrides = if asked(FactKind::Overrides) { first_list(nodes, |node| self.overrides(node)) } else { Vec::new() };
        let declared = if asked(FactKind::Type) { first(nodes, |node| self.declared_result(node)) } else { None };
        let none = ty.is_none() && declared.is_none() && shape.is_none() && call.is_none() && constant_value.is_none() && overrides.is_empty();
        if none && annotations.is_empty() {
            return None;
        }
        let more = MoreFacts { scopes, overrides, function_result: declared, ..MoreFacts::default() }.into();
        Some(SpanFacts { ty, shape: shape.map(Box::new), call: call.map(Box::new), annotations, constant: constant_value, members, more })
    }

    /// The members of `ty`, one value for every span whose type has the same declaration.
    fn members(&self, ty: &TsType) -> Option<Arc<TypeMembers>> {
        let Some(located) = declaration_of(ty) else { return object_members(ty).map(Arc::new) };
        let mut declarations = self.members.borrow_mut();
        let known = declarations.entry(Arc::as_ptr(&located.decl)).or_default();
        if let Some((_, members)) = known.iter().find(|(seen, _)| seen.scope.is(&located.scope)) {
            return members.clone();
        }
        let members = declared_members(&located).map(Arc::new);
        known.push((located, members.clone()));
        members
    }

    fn expression(&self, node: &'t SyntaxNode) -> Option<TsType> {
        exprs::is_expression(&node.kind).then(|| self.typer.type_of(node))
    }

    fn type_fact(&self, node: &'t SyntaxNode) -> Option<TypeRef> {
        if exprs::is_expression(&node.kind) {
            return type_ref(&self.typer.type_of(node));
        }
        if node.kind != "variableDeclaration" {
            return None;
        }
        let site = self.typer.model.site(&variable_name(node)?.span)?;
        type_ref(&self.typer.variable(site))
    }

    /// Whether what a function or a variable declares takes `any`, as its function result: `any`
    /// when it does, `never` when it does not and `unknown` when that cannot be told.
    fn declared_result(&self, node: &'t SyntaxNode) -> Option<TypeRef> {
        // for a call, which declares nothing, the result says that it gives a decorator
        if node.kind == SINGLE && self.typer.gives_decorator(node) {
            return TypeRef::of("ClassDecorator").ok();
        }
        let name = match self.typer.declared_takes(node)? {
            Takes::Yes => "any",
            Takes::Unknown => "unknown",
            Takes::No => "never",
        };
        TypeRef::of(name).ok()
    }

    fn call(&self, node: &'t SyntaxNode) -> Option<CallTarget> {
        if node.kind != SINGLE {
            return None;
        }
        let found = parts(node);
        if found.len() < 2 {
            return None;
        }
        let resolved: Option<Call> = if token(found[0]) == "new" {
            self.typer.constructed(node)
        } else if found.len() == 2 && found[1].kind == "arguments" {
            self.typer.call(node)
        } else {
            None
        };
        resolved.map(|call| target(if call.owner.is_empty() { self.path } else { &call.owner }, &call.name, &call.sig, call.is_static))
    }

    fn declared(&self, node: &SyntaxNode) -> Option<Sym> {
        self.typer.model.module.own(&text(child(node, "identifier")?))
    }
}

/// Shapes of types and the class around a node.
impl<'t> FactBuilder<'t> {
    fn shape_of_type(&self, node: &'t SyntaxNode) -> Option<TypeShape> {
        sym_of_type(&self.expression(node)?).and_then(|sym| shape_of(&sym))
    }

    fn shape(&self, node: &'t SyntaxNode) -> Option<TypeShape> {
        let sym = if matches!(node.kind.as_str(), CLASS | "interfaceDeclaration" | "enumDeclaration") { self.declared(node) } else { self.expression(node).and_then(|ty| sym_of_type(&ty)) };
        sym.and_then(|sym| shape_of(&sym))
    }

    fn decorators(&self, node: &'t SyntaxNode) -> Vec<String> {
        if node.kind == CLASS || node.kind == CLASS_ELEMENT {
            return decorators(child(node, DECORATORS));
        }
        let parent = if node.kind == MEMBER { self.typer.model.parent(node) } else { None };
        match parent {
            Some(parent) if parent.kind == CLASS_ELEMENT => decorators(child(parent, DECORATORS)),
            _ => Vec::new(),
        }
    }

    fn enclosing(&self, node: &SyntaxNode) -> Vec<String> {
        let mut names = Vec::new();
        let mut current = self.typer.model.parent(node);
        while let Some(found) = current {
            if found.kind == CLASS && node.kind != CLASS {
                names.extend(decorators(child(found, DECORATORS)));
            }
            current = self.typer.model.parent(found);
        }
        names
    }

    fn overrides(&self, node: &'t SyntaxNode) -> Vec<CallTarget> {
        let Some(name) = (if node.kind == MEMBER { child(node, "propertyName") } else { None }) else {
            return Vec::new();
        };
        let is_static = child(node, "propertyMemberBase").is_some_and(|base| has_token(base, "static"));
        let Some(sym) = self.enclosing_class(node).filter(|_| !is_static).and_then(|owner| self.declared(owner)) else {
            return Vec::new();
        };
        let name = text(name);
        let mut found = Vec::new();
        for located in sym.of(DeclKind::Class) {
            for base in bases(&located.decl, &located.scope) {
                if let Some(inherited) = self.typer.find_member(&base, &name) {
                    found.push(inherited_target(&inherited, &name));
                }
            }
        }
        found
    }

    fn enclosing_class(&self, node: &SyntaxNode) -> Option<&'t SyntaxNode> {
        let mut current = self.typer.model.parent(node);
        while let Some(found) = current {
            if found.kind == CLASS {
                return Some(found);
            }
            current = self.typer.model.parent(found);
        }
        None
    }
}

fn inherited_target(found: &Found, name: &str) -> CallTarget {
    let sig = found.sigs.first().cloned().unwrap_or_else(|| Sig { type_params: Vec::new(), params: Vec::new(), returns: found.ty.clone(), guard: None });
    target(&found.owner, name, &sig, false)
}
