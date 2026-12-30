//! What makes a function a UI component or a decorator factory, whose names are capitalised on
//! purpose: it returns an element, it says so in its types, or it takes `children`.

use crate::domain::checks::type_text::{split_arrow, split_outer};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, TypeRef};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

/// The last segment of the written types that only an element, a component or a decorator has.
const COMPONENT_TYPES: [&str; 18] = [
    "Element", "JSXElement", "JSXNode", "ReactElement", "ReactNode", "ReactPortal", "VNode", "FC", "VFC", "FunctionComponent",
    "FunctionalComponent", "ComponentType", "ComponentClass", "Component", "ClassDecorator", "PropertyDecorator",
    "MethodDecorator", "ParameterDecorator",
];
/// The functions that build an element without JSX.
const ELEMENT_FACTORIES: [&str; 4] = ["createElement", "jsx", "jsxs", "jsxDEV"];
/// The props type that only a component takes.
const CHILDREN_PROPS: &str = "PropsWithChildren";
/// The nodes between a function and its signature or body.
const SIGNATURE: [&str; 6] = [
    "singleExpression", "anonymousFunction", "arrowFunctionDeclaration", "arrowFunctionParameters", "functionDeclaration",
    "callSignature",
];
/// The nodes whose `return` statements are not the ones of the enclosing function.
const NESTED: [&str; 4] = ["anonymousFunction", "functionDeclaration", "classDeclaration", "classElement"];

/// Whether a function of this file, with the written type of its variable, is a component or a
/// decorator factory.
pub(super) fn is_component_function(function: &SyntaxNode, annotation: Option<&SyntaxNode>, types: &LocalTypes<'_>) -> bool {
    let first = first_parameter(function);
    annotation.is_some_and(is_component_annotation)
        || signature_parts(function, "typeAnnotation").into_iter().any(is_component_annotation)
        || first.is_some_and(|first| takes_children(first) || types.give_children(first))
        || first.and_then(parameter_name).is_some_and(|name| reads_children(function, name))
        || returns_element(function)
}

/// The written signature of a callee, as far as the type facts know it.
pub(super) struct Signature {
    /// The return type, when it is known.
    pub(super) returns: Option<String>,
    /// The type of the first parameter.
    first: Option<String>,
}

impl Signature {
    /// The signature that a printed function type such as `<T>(value: T) => A<T>` shows.
    pub(super) fn of_printed(written: &str) -> Option<Self> {
        let (before, returns) = split_arrow(written)?;
        let (_, parameters) = before.strip_suffix(')')?.split_once('(')?;
        let first = split_outer(parameters, ',').first().and_then(|first| first.split_once(':')).map(|(_, ty)| ty.trim().to_owned());
        Some(Self { returns: Some(returns.to_owned()), first })
    }

    /// The signature of the target of a call.
    pub(super) fn of_call(target: &CallTarget) -> Self {
        Self { returns: target.return_type.as_ref().map(TypeRef::display), first: target.parameters.first().map(TypeRef::display) }
    }

    /// Whether this is the signature of a component or a decorator factory.
    pub(super) fn is_component(&self) -> bool {
        let returns = self.returns.as_deref().is_some_and(names_component);
        let children = self.first.as_deref().is_some_and(|first| first.contains(CHILDREN_PROPS) || has_member(first, "children"));
        returns || children
    }
}

/// Whether the printed object type `{ a: T; children?: U; }` declares `member`.
fn has_member(written: &str, member: &str) -> bool {
    let inner = written.trim().strip_prefix('{').and_then(|rest| rest.strip_suffix('}'));
    inner.is_some_and(|inner| {
        split_outer(inner, ';').iter().any(|field| {
            field.split(':').next().is_some_and(|name| name.trim().trim_end_matches('?') == member)
        })
    })
}

/// Whether a member of the written union is one of [`COMPONENT_TYPES`].
fn names_component(written: &str) -> bool {
    split_outer(written.trim_start_matches(':'), '|').iter().any(|member| {
        let head = member.trim().split('<').next().unwrap_or_default();
        COMPONENT_TYPES.contains(&head.rsplit('.').next().unwrap_or(head))
    })
}

fn is_component_annotation(annotation: &SyntaxNode) -> bool {
    names_component(&text(annotation))
}

/// The children of kind `kind` of the function and of the nodes of its signature.
fn signature_parts<'t>(node: &'t SyntaxNode, kind: &str) -> Vec<&'t SyntaxNode> {
    let mut found: Vec<&SyntaxNode> = node.children.iter().filter(|child| child.kind == kind).collect();
    for child in node.children.iter().filter(|child| SIGNATURE.contains(&child.kind.as_str())) {
        found.extend(signature_parts(child, kind));
    }
    found
}

fn first_parameter(function: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut lists = signature_parts(function, "parameterList");
    lists.extend(signature_parts(function, "formalParameterList"));
    // TypeScript wraps the parameter once more; `this: T` types the receiver and is no parameter
    let listed = lists.first().and_then(|list| {
        let parameters = list.children.iter().filter(|part| !part.children.is_empty()).map(|first| match first.children.as_slice() {
            [only] if first.kind == "parameter" => only,
            _ => first,
        });
        parameters.into_iter().find(|parameter| leaves(parameter).first().is_none_or(|leaf| leaf_text(leaf) != "this"))
    });
    // `props => ...` has no list
    listed.or_else(|| signature_parts(function, "arrowFunctionParameters").first().copied())
}

/// Whether the parameter destructures or types a `children` member.
fn takes_children(first: &SyntaxNode) -> bool {
    visits(first, &|kind| matches!(kind, "typeAnnotation" | "objectLiteral"))
        .into_iter()
        .flat_map(|visit| leaves(visit.node))
        .any(|leaf| matches!(leaf_text(leaf), "children" | CHILDREN_PROPS))
}

/// The name of a parameter that is not a destructuring pattern.
fn parameter_name(parameter: &SyntaxNode) -> Option<&str> {
    let written: Vec<&SyntaxNode> = if parameter.children.is_empty() {
        vec![parameter]
    } else {
        parameter.children.iter().filter(|child| child.kind != "typeAnnotation").flat_map(leaves).collect()
    };
    let is_pattern = written.iter().any(|leaf| matches!(leaf_text(leaf), "{" | "["));
    written.iter().find(|leaf| leaf.kind == "Identifier" && !is_pattern).map(|leaf| leaf_text(leaf))
}

/// Whether the function reads `children` of the value named `props`, as a member or by
/// destructuring it.
fn reads_children(function: &SyntaxNode, props: &str) -> bool {
    visits(function, &|kind| matches!(kind, "singleExpression" | "variableDeclaration"))
        .into_iter()
        .any(|visit| match visit.node.children.as_slice() {
            [receiver, dot, member] if matches!(leaf_text(dot), "." | "?.") => text(receiver) == props && text(member) == "children",
            [pattern, .., value] if visit.node.kind == "variableDeclaration" => {
                text(value) == props && leaves(pattern).iter().any(|leaf| leaf_text(leaf) == "children")
            }
            _ => false,
        })
}

/// The interfaces and type aliases that the file itself declares, by name.
pub(super) struct LocalTypes<'t>(BTreeMap<String, &'t SyntaxNode>);

impl<'t> LocalTypes<'t> {
    pub(super) fn read(root: &'t SyntaxNode) -> Self {
        let declared = visits(root, &|kind| matches!(kind, "interfaceDeclaration" | "typeAliasDeclaration"));
        Self(
            declared
                .into_iter()
                .filter_map(|visit| {
                    let name = visit.node.children.iter().find(|child| child.kind == "identifier")?;
                    Some((text(name), visit.node))
                })
                .collect(),
        )
    }

    /// Whether the written type of the parameter is, extends or intersects a type of this file
    /// that has a `children` member.
    fn give_children(&self, parameter: &SyntaxNode) -> bool {
        parameter
            .children
            .iter()
            .filter(|child| child.kind == "typeAnnotation")
            .any(|annotation| self.has_children(annotation, &mut BTreeSet::new()))
    }

    /// `seen` holds the names already followed, as types may refer to each other.
    fn has_children(&self, ty: &SyntaxNode, seen: &mut BTreeSet<String>) -> bool {
        match ty.kind.as_str() {
            "typeReference" => {
                let name = ty.children.first().map(text).unwrap_or_default();
                let declared = self.0.get(&name).copied();
                declared.filter(|_| seen.insert(name)).is_some_and(|declared| self.has_children(declared, seen))
            }
            // only its own members: a nested object's `children` is not the props'
            "objectType" => visits(ty, &|kind| kind == "propertySignatur")
                .into_iter()
                .filter(|visit| visit.ancestors.iter().filter(|node| node.kind == "objectType").count() == 1)
                .any(|visit| visit.node.children.first().is_some_and(|name| text(name) == "children")),
            _ => ty.children.iter().any(|child| self.has_children(child, seen)),
        }
    }
}

/// Whether the function can return an element.
fn returns_element(function: &SyntaxNode) -> bool {
    let bodies = signature_parts(function, "arrowFunctionBody");
    let direct = bodies.iter().flat_map(|body| body.children.iter()).any(is_element);
    let blocks = bodies.iter().copied().chain(signature_parts(function, "functionBody"));
    direct || blocks.flat_map(returned).any(is_element)
}

/// The expressions of the `return` statements below `node` that belong to the same function.
fn returned(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in node.children.iter().filter(|child| !NESTED.contains(&child.kind.as_str())) {
        if child.kind == "returnStatement" {
            found.extend(child.children.iter().filter(|part| part.kind == "expressionSequence"));
        } else if child.kind != "singleExpression" {
            found.extend(returned(child));
        }
    }
    found
}

/// Whether a callee names a function that builds an element, such as `React.createElement`.
pub(super) fn is_element_factory(callee: &SyntaxNode) -> bool {
    leaves(callee).last().is_some_and(|leaf| ELEMENT_FACTORIES.contains(&leaf_text(leaf)))
}

/// Whether an expression is JSX, an element factory call, or a choice between such.
fn is_element(expression: &SyntaxNode) -> bool {
    if expression.kind.starts_with("jsx") {
        return true;
    }
    if let [callee, arguments] = expression.children.as_slice()
        && arguments.kind == "arguments"
    {
        return is_element_factory(callee);
    }
    let chooses = expression.kind == "expressionSequence"
        || expression.children.len() == 1
        || expression.children.iter().any(|child| matches!(leaf_text(child), "&&" | "||" | "??" | "?" | "("));
    chooses && expression.children.iter().any(is_element)
}
