//! `new T(...)` where `T` is a plain class with only static methods and fields, so that the
//! instance carries nothing, and the instance is kept (stored in a field or a local that is not only
//! used as an object, returned, passed as a `T`) or used to reach a static member. An instance
//! that is dropped, asserted, passed as an `Object` or only asked for a method of `Object` is used
//! as any object is. Nothing is reported when the members or the shape are unknown, when the
//! creation has a class body, or when a supertype adds an instance member.
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeKind, TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const OBJECT: &str = "java.lang.Object";

/// What the check reads: expressions with the members and shape of the created type, and the
/// calls that the instance reaches.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Members, FactKind::Shape, FactKind::Type, FactKind::Call])
}

/// The finder of the static-class-instantiation check.
pub fn static_class_instantiation() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter(|visit| visit.node.children.iter().any(plain_creator) && static_only(visit.node, types))
            .filter(|visit| kept_or_static_access(visit, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn kept_or_static_access(creation: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let Some(created) = types.type_of(&creation.node.span) else { return false };
    let flow = Flow { created: &created.name, types, seen: BTreeSet::new() };
    flow.of(creation.node, &creation.ancestors)
}

/// Where the value of an expression goes.
#[derive(Clone)]
struct Flow<'a> {
    /// The qualified name of the class that was instantiated.
    created: &'a str,
    types: &'a UnitTypeFacts,
    /// The locals already followed.
    seen: BTreeSet<String>,
}

impl Flow<'_> {
    /// Whether the value of `node`, under `ancestors`, is kept or reaches a static member.
    fn of(&self, node: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        let Some((parent, above)) = ancestors.split_last() else { return false };
        match parent.kind.as_str() {
            "primary" => self.of(parent, above),
            EXPRESSION => self.in_expression(node, parent, above),
            "statement" => parent.children.first().is_some_and(|word| matches!(word.kind.as_str(), "'return'" | "'yield'")),
            "lambdaBody" => true,
            "variableInitializer" => above.last().is_some_and(|holder| holder.kind == "arrayInitializer") || self.of(parent, above),
            "variableDeclarator" | "localVariableDeclaration" => self.declared(parent, above),
            "expressionList" => self.argument(node, parent, above),
            _ => false,
        }
    }

    fn in_expression(&self, node: &SyntaxNode, parent: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
        let parts = &parent.children;
        let first = parts.first().is_some_and(|part| std::ptr::eq(part, node));
        let second = parts.get(1).map_or("", |part| part.kind.as_str());
        match second {
            _ if parts.len() == 1 => self.of(parent, above),
            "'.'" if first => parts.get(2).is_some_and(|member| self.static_member(parent, member)),
            "'='" if !first => self.assigned(parts.first(), above),
            "'?'" if !first => self.of(parent, above),
            // a parenthesized or cast value is the value
            _ if parts.first().is_some_and(|part| part.kind == "'('") => self.of(parent, above),
            _ => false,
        }
    }

    /// A field is static, and so is a method that resolves to a static one.
    fn static_member(&self, access: &SyntaxNode, member: &SyntaxNode) -> bool {
        member.kind == "identifier" || self.types.call_target(&access.span).is_some_and(|target| target.is_static)
    }

    fn declared(&self, declaration: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
        if above.last().is_some_and(|holder| holder.kind == "fieldDeclaration") {
            return true;
        }
        declared_name(declaration).is_none_or(|name| self.local(&name, above))
    }

    /// An assignment keeps the value unless the target is a local of the body.
    fn assigned(&self, target: Option<&SyntaxNode>, above: &[&SyntaxNode]) -> bool {
        let Some(name) = target.and_then(simple_name) else { return true };
        let declared = body_of(above).is_some_and(|body| {
            all_descendants(body).into_iter().any(|node| declared_name(node).is_some_and(|found| found == name))
        });
        !declared || self.local(&name, above)
    }

    /// Whether the local `name` is never read, or one of its reads keeps the value.
    fn local(&self, name: &str, above: &[&SyntaxNode]) -> bool {
        let Some(body) = body_of(above) else { return true };
        if self.seen.contains(name) {
            return false;
        }
        let mut next = self.clone();
        next.seen.insert(name.to_owned());
        let reads: Vec<_> = visits(body, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| simple_name(visit.node).as_deref() == Some(name) && !is_assignment_target(visit))
            .collect();
        reads.is_empty() || reads.iter().any(|read| next.of(read.node, &read.ancestors))
    }

    /// Whether the parameter that takes the argument keeps the value as its own class. A target
    /// that is not resolved says nothing.
    fn argument(&self, node: &SyntaxNode, list: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
        let Some(call) = above.iter().rev().find(|holder| holder.kind == EXPRESSION) else { return false };
        let Some(target) = self.types.call_target(&call.span) else { return false };
        let arguments: Vec<_> = list.children.iter().filter(|part| part.kind == EXPRESSION).collect();
        let Some(index) = arguments.iter().position(|argument| std::ptr::eq(*argument, node)) else { return false };
        let Some(parameter) = target.parameters.get(index).or_else(|| target.parameters.last()) else { return false };
        if parameter.name == self.created {
            return true;
        }
        // A type variable is erased to `Object`; the instance is kept when the call or its
        // receiver is of the class, as `List<T>` or `T`.
        let generic = !target.type_parameters.is_empty() || !target.declaring_type_parameters.is_empty();
        generic && (self.mentions(call) || call.children.first().is_some_and(|receiver| self.mentions(receiver)))
    }

    fn mentions(&self, expression: &SyntaxNode) -> bool {
        self.types.type_of(&expression.span).is_some_and(|ty| self.names(ty))
    }

    fn names(&self, ty: &TypeRef) -> bool {
        ty.name == self.created || ty.arguments.iter().any(|argument| self.names(argument))
    }
}

/// The outermost block of the method, initializer or lambda that `ancestors` are in, within the
/// nearest class.
fn body_of<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    let start = ancestors.iter().rposition(|node| node.kind == "classBody").map_or(0, |at| at + 1);
    ancestors[start..].iter().find(|node| node.kind == "block").copied()
}

/// The name a local declaration declares.
fn declared_name(declaration: &SyntaxNode) -> Option<String> {
    let identifier = match declaration.kind.as_str() {
        "variableDeclarator" => declaration
            .children
            .iter()
            .find(|part| part.kind == "variableDeclaratorId")
            .and_then(|id| id.children.first()),
        "localVariableDeclaration" => declaration.children.iter().find(|part| part.kind == "identifier"),
        _ => None,
    };
    identifier.map(text)
}

/// The name an expression consists of, when it is one bare name.
fn simple_name(expression: &SyntaxNode) -> Option<String> {
    let [primary] = expression.children.as_slice() else { return None };
    let [identifier] = primary.children.as_slice() else { return None };
    (primary.kind == "primary" && identifier.kind == "identifier").then(|| text(identifier))
}

fn is_assignment_target(visit: &Visit<'_>) -> bool {
    visit.parent().is_some_and(|parent| {
        parent.children.get(1).is_some_and(|operator| operator.kind == "'='")
            && parent.children.first().is_some_and(|target| std::ptr::eq(target, visit.node))
    })
}

fn plain_creator(node: &SyntaxNode) -> bool {
    node.kind == "creator"
        && !node.children.iter().any(|rest| {
            rest.kind == "classCreatorRest" && rest.children.iter().any(|p| p.kind == "classBody")
        })
}

fn static_only(creation: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let plain = types
        .shape_of(&creation.span)
        .is_some_and(|shape| shape.kind == TypeKind::Class && !shape.is_abstract);
    plain && types.members_of(&creation.span).is_some_and(only_static)
}

fn only_static(members: &TypeMembers) -> bool {
    let methods: Vec<_> = members
        .methods
        .iter()
        .filter(|method| !method.name.starts_with('<'))
        .collect();
    members.unresolved_methods == 0
        && !methods.is_empty()
        && methods.iter().all(|method| method.is_static)
        && members.fields.iter().all(|field| field.is_static)
        && members.inherited_fields.iter().all(|field| field.is_static)
        && members.inherited_methods.iter().all(|method| {
            method.is_static
                || method
                    .declaring_type
                    .as_ref()
                    .is_some_and(|ty| ty.name == OBJECT)
        })
        && members
            .ancestors
            .iter()
            .all(|ancestor| ancestor.name == OBJECT)
}
