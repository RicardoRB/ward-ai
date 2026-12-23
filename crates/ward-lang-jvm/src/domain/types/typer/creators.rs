//! Types `new`: class instances, diamonds, arrays.
use super::calls::Prepared;
use super::{Typed, Typer};
use crate::domain::types::jtype::{Bindings, JType};
use crate::domain::types::model::CONSTRUCTOR;
use crate::domain::types::syntax::{child, text, token};
use crate::domain::types::written::Written;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

impl Typer {
    pub(super) fn creator(&mut self, creator: &SyntaxNode, target: Option<&JType>) -> Typed {
        let Some(name) = child(creator, "createdName") else {
            self.walk_children(creator);
            return Typed::default();
        };
        if let Some(rest) = child(creator, "arrayCreatorRest") {
            return self.array_creation(name, rest);
        }
        let rest = child(creator, "classCreatorRest");
        let prepared = rest.map_or_else(Prepared::none, |found| self.prepare(found));
        if let Some(body) = rest.and_then(|found| child(found, "classBody")) {
            self.walk_children(body);
        }
        let Some(created) = self.created_type(name, target) else { return Typed::default() };
        let constructors = self.classes.methods(&created, CONSTRUCTOR);
        let constructed = self.resolve(&constructors, &prepared);
        let typed = Typed::of(created);
        match constructed.call {
            Some(call) => Typed { varargs_array_needed: constructed.varargs_array_needed, ..typed.with_call(call) },
            None => typed,
        }
    }

    fn array_creation(&mut self, name: &SyntaxNode, rest: &SyntaxNode) -> Typed {
        let element = child(name, "primitiveType")
            .map(|primitive| JType::Primitive(text(primitive)))
            .or_else(|| self.created_type(name, None));
        self.walk_children(rest);
        let dimensions = rest.children.iter().filter(|part| token(part) == "[").count();
        Typed::maybe(element.map(|found| JType::array_of(found, dimensions)))
    }

    fn created_type(&self, name: &SyntaxNode, target: Option<&JType>) -> Option<JType> {
        let mut segments = Vec::new();
        let mut arguments: Option<&SyntaxNode> = None;
        for part in &name.children {
            match part.kind.as_str() {
                "identifier" => {
                    segments.push(text(part));
                    arguments = None;
                }
                "typeArgumentsOrDiamond" => arguments = Some(part),
                _ => {}
            }
        }
        let names: Vec<&str> = segments.iter().map(String::as_str).collect();
        let binary = self.binary_name(&names)?;
        Some(self.with_arguments(&binary, arguments, target))
    }

    fn with_arguments(&self, binary: &str, arguments: Option<&SyntaxNode>, target: Option<&JType>) -> JType {
        let written = arguments.and_then(|found| child(found, "typeArguments"));
        if let Some(list) = written {
            let exists = |candidate: &str| self.classes.exists(candidate);
            let args = Written { scope: &self.scope, exists: &exists }.type_arguments(list);
            return JType::Class { name: binary.to_owned(), args };
        }
        let raw = JType::class(binary);
        if arguments.is_some() { self.diamond(raw, target) } else { raw }
    }

    /// The arguments of `new C<>()` from the type the result is assigned to.
    fn diamond(&self, raw: JType, target: Option<&JType>) -> JType {
        let (Some(owner), Some(JType::Class { name: wanted, args: wanted_args })) = (self.classes.find(raw.erased_name()), target) else {
            return raw;
        };
        let Some(JType::Class { args: view, .. }) = self.classes.as_super(&self.classes.self_type(raw.erased_name()), wanted) else {
            return raw;
        };
        if view.len() != wanted_args.len() {
            return raw;
        }
        let variables: HashSet<String> = owner.type_params.iter().map(|p| p.name.clone()).collect();
        let mut bound = Bindings::new();
        for (pattern, actual) in view.iter().zip(wanted_args) {
            self.classes.unify(pattern, actual, &variables, &mut bound);
        }
        let args: Option<Vec<JType>> = owner.type_params.iter().map(|p| bound.get(&p.name).cloned()).collect();
        args.map_or(raw.clone(), |found| JType::Class { name: raw.erased_name().to_owned(), args: found })
    }
}
