//! Java checks on annotations that sit where they mean nothing or contradict each other:
//! nullness annotations on primitives, `void` and `Optional`, injection annotations on abstract
//! classes, scope annotations on interfaces and a test parameter with one value.
use crate::domain::checks::jnodes::{kids, members_of, modifiers};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

pub(crate) const NULLABLE: [&str; 3] = ["Nullable", "CheckForNull", "NullableDecl"];
pub(crate) const NULLNESS: [&str; 7] = ["Nullable", "CheckForNull", "NullableDecl", "NonNull", "Nonnull", "NotNull", "NonNullDecl"];
pub(crate) const PRIMITIVES: [&str; 8] = ["int", "long", "short", "byte", "char", "boolean", "float", "double"];
const OPTIONALS: [&str; 4] = ["Optional", "OptionalInt", "OptionalLong", "OptionalDouble"];
const SCOPES: [&str; 5] = ["Singleton", "RequestScoped", "SessionScoped", "ApplicationScoped", "ConversationScoped"];
const MODIFIER_WRAPPERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];

/// The annotations written among the modifiers of a declaration, in source order.
pub(crate) fn annotations(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &holder.children {
        if child.kind == "annotation" {
            found.push(child);
        } else if MODIFIER_WRAPPERS.contains(&child.kind.as_str()) {
            found.extend(annotations(child));
        }
    }
    found
}

pub(crate) fn simple_name(annotation: &SyntaxNode) -> String {
    let spelled = annotation.child("qualifiedName").map(text).unwrap_or_default();
    spelled.rsplit('.').next().unwrap_or_default().to_owned()
}

pub(crate) fn named<'a>(holder: &'a SyntaxNode, wanted: &[&str]) -> Vec<&'a SyntaxNode> {
    annotations(holder).into_iter().filter(|a| wanted.contains(&simple_name(a).as_str())).collect()
}

/// A declaration with its annotations and the node of its type.
pub(crate) struct Declared<'a> {
    pub(crate) annotations: Vec<&'a SyntaxNode>,
    pub(crate) ty: &'a SyntaxNode,
}

fn member_type(member: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = member.child("genericMethodDeclaration").and_then(|g| g.child("methodDeclaration"));
    let declaration = inner.or_else(|| member.child("methodDeclaration"));
    match declaration {
        Some(method) => method.child("typeTypeOrVoid"),
        None => member.child("fieldDeclaration")?.child("typeType"),
    }
}

/// The fields, methods, parameters and local variables of the file, with the type each declares.
pub(crate) fn declarations(root: &SyntaxNode) -> Vec<Declared<'_>> {
    let kinds = ["classBodyDeclaration", "formalParameter", "localVariableDeclaration"];
    visits(root, &|k| kinds.contains(&k))
        .into_iter()
        .filter_map(|v| {
            let ty = if v.node.kind == "classBodyDeclaration" {
                member_type(v.node.child("memberDeclaration")?)?
            } else {
                v.node.child("typeType")?
            };
            Some(Declared { annotations: annotations(v.node), ty })
        })
        .collect()
}

fn nullable_on(accepts: fn(&str) -> bool) -> FindBoxed {
    Box::new(move |root, _| {
        declarations(root)
            .into_iter()
            .filter(|d| accepts(&text(d.ty)))
            .flat_map(|d| d.annotations.into_iter().filter(|a| NULLABLE.contains(&simple_name(a).as_str())))
            .map(|a| Hit::at(a.span))
            .collect()
    })
}

/// A nullness annotation on a primitive variable, parameter, field or method.
pub fn nullable_primitive() -> FindBoxed {
    nullable_on(|ty| PRIMITIVES.contains(&ty))
}

/// A nullness annotation on a method that returns nothing.
pub fn nullable_void() -> FindBoxed {
    nullable_on(|ty| ty == "void")
}

/// A nullness annotation on an `Optional`.
pub fn nullable_optional() -> FindBoxed {
    nullable_on(|ty| {
        let bare = ty.split('<').next().unwrap_or_default();
        OPTIONALS.contains(&bare.rsplit('.').next().unwrap_or_default())
    })
}

/// A declaration that carries two different nullness annotations.
pub fn multiple_nullness_annotations() -> FindBoxed {
    Box::new(|root, _| {
        declarations(root)
            .into_iter()
            .filter_map(|d| {
                let marks: Vec<&SyntaxNode> =
                    d.annotations.into_iter().filter(|a| NULLNESS.contains(&simple_name(a).as_str())).collect();
                let first = simple_name(marks.first()?);
                marks.into_iter().find(|a| simple_name(a) != first).map(|a| Hit::at(a.span))
            })
            .collect()
    })
}

pub(crate) fn constructors(root: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    visits(root, &|k| k == "classBodyDeclaration")
        .into_iter()
        .filter_map(|v| {
            let member = v.node.child("memberDeclaration")?.child("constructorDeclaration")?;
            Some((v.node, member))
        })
        .collect()
}

/// A constructor that carries both the injection and the assisted injection annotation.
pub fn assisted_inject_and_inject_on_constructor() -> FindBoxed {
    Box::new(|root, _| {
        constructors(root)
            .into_iter()
            .filter(|(holder, _)| !named(holder, &["Inject"]).is_empty() && !named(holder, &["AssistedInject"]).is_empty())
            .map(|(_, constructor)| Hit::at(constructor.span))
            .collect()
    })
}

/// A constructor annotated for injection in an abstract class, which is never constructed.
pub fn inject_on_abstract_class_constructor() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration")
            .into_iter()
            .filter(|v| modifiers(v).iter().any(|m| m == "abstract"))
            .flat_map(|v| members_of(v.node))
            .filter(|m| m.node.kind == "constructorDeclaration" && !named(m.holder, &["Inject"]).is_empty())
            .map(|m| Hit::at(m.node.span))
            .collect()
    })
}

fn modifier_scope(spelled: &str) -> bool {
    let name = spelled.trim_start_matches('@').split('(').next().unwrap_or_default();
    SCOPES.contains(&name.rsplit('.').next().unwrap_or_default())
}

/// A scope annotation on an interface or an abstract class, where it has no effect.
pub fn scope_on_interface_or_abstract_class() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "classDeclaration" | "interfaceDeclaration"))
            .into_iter()
            .filter(|v| v.node.kind == "interfaceDeclaration" || modifiers(v).iter().any(|m| m == "abstract"))
            .filter(|v| modifiers(v).iter().any(|m| modifier_scope(m)))
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

/// A `@Test` method whose name starts with `test`.
pub fn test_method_prefix() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classBodyDeclaration")
            .into_iter()
            .filter(|v| !named(v.node, &["Test"]).is_empty())
            .filter_map(|v| v.node.child("memberDeclaration")?.child("methodDeclaration"))
            .filter_map(|method| method.child("identifier"))
            .filter(|name| {
                let word = text(name);
                word.strip_prefix("test").and_then(|rest| rest.chars().next()).is_some_and(|c| c.is_uppercase() || c == '_')
            })
            .map(|name| Hit::with(name.span, text(name)))
            .collect()
    })
}

/// Whether the value of an annotation is one element: a bare value or an array of one.
fn single_value(value: &SyntaxNode) -> bool {
    if value.children.iter().any(|c| c.kind == "'{'") {
        kids(value, "annotationValue").len() == 1
    } else {
        true
    }
}

/// A `@TestParameter` that lists one value, as `@TestParameter("a")` or `@TestParameter({"a"})`.
pub fn single_value_test_parameter() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "annotation")
            .into_iter()
            .map(|v| v.node)
            .filter(|a| simple_name(a) == "TestParameter")
            .filter(|a| {
                let Some(values) = a.child("annotationFieldValues") else {
                    return false;
                };
                let [field] = kids(values, "annotationFieldValue")[..] else {
                    return false;
                };
                let named = field.child("identifier").map(text);
                named.as_deref().is_none_or(|n| n == "value") && field.child("annotationValue").is_some_and(single_value)
            })
            .map(|a| Hit::at(a.span))
            .collect()
    })
}
