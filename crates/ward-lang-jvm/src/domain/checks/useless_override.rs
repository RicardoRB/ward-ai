//! A method that only calls the method it overrides. A `public` or `protected` override may widen
//! the access of the inherited method, so it is reported only when that method is known to have the
//! same access: from the superclass the file declares, or from the facts of the `super` call and of
//! the methods the override overrides.
use super::file_types::{body_holders, local_type, member_type, top_type};
use super::imports;
use super::jnodes::{kid, kids, name, parameter_types, simple_name};
use super::support::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{Accessibility, CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// The annotations that change nothing about the method.
const PLAIN_ANNOTATIONS: [&str; 4] = [
    "Override",
    "java.lang.Override",
    "SuppressWarnings",
    "java.lang.SuppressWarnings",
];

/// The longest chain of superclasses followed in one file.
const MAX_DEPTH: usize = 16;

/// What `delegating-override` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &["expression", "methodDeclaration"],
        &[FactKind::Call, FactKind::Overrides],
    )
}

/// A method whose body only calls `super.<same name>` with its own parameters, in order, and whose
/// signature changes nothing: an annotated parameter, another annotation, `final`, `synchronized`
/// or a wider access make the override do something. A `throws` clause cannot drop what `super`
/// throws, so it does not count.
pub fn delegating_override() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|k| k == "classBodyDeclaration")
            .iter()
            .filter(|visit| useless(root, types, visit))
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// An override that only delegates.
struct Delegating<'a> {
    method: &'a SyntaxNode,
    name: String,
    /// The `super.<name>(...)` expression.
    call: &'a SyntaxNode,
}

fn useless(root: &SyntaxNode, types: &UnitTypeFacts, visit: &Visit<'_>) -> bool {
    let holder = visit.node;
    let Some(found) = delegating_method(holder) else {
        return false;
    };
    if !changes_nothing(holder, found.method) {
        return false;
    }
    let Some(access) = written_access(holder) else {
        // Java forbids narrowing, so the overridden method is package-private in the same package.
        return true;
    };
    match base_in_file(root, &visit.ancestors, &found) {
        Some(inherited) => inherited == access,
        None => inherits_same(root, types, &found, access),
    }
}

/// The method of a member that only delegates to `super`.
fn delegating_method(holder: &SyntaxNode) -> Option<Delegating<'_>> {
    let method = kid(holder, "methodDeclaration").or_else(|| {
        let member = kid(holder, "memberDeclaration")?;
        kid(member, "methodDeclaration").or_else(|| {
            kid(member, "genericMethodDeclaration").and_then(|g| kid(g, "methodDeclaration"))
        })
    })?;
    let [_, name_node, params, .., body] = method.children.as_slice() else {
        return None;
    };
    if all_descendants(params).iter().any(|n| n.kind == "annotation") {
        return None;
    }
    let names: Vec<String> = all_descendants(params)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect();
    let name = text(name_node);
    let (call, arguments) = delegated_call(body, &name)?;
    (arguments == names).then_some(Delegating { method, name, call })
}

/// The expression and the arguments of the one `super.<name>(...)` statement that makes up `body`.
fn delegated_call<'a>(body: &'a SyntaxNode, name: &str) -> Option<(&'a SyntaxNode, Vec<String>)> {
    let block = kid(body, "block")?;
    let [_, wrapper, _] = block.children.as_slice() else {
        return None;
    };
    let statement = wrapper.children.first().filter(|c| c.kind == "statement")?;
    let expression = kid(statement, "expression")?;
    let [sup, dot, call] = expression.children.as_slice() else {
        return None;
    };
    let [callee, arguments] = call.children.as_slice() else {
        return None;
    };
    let plain = statement.children.len() == 2
        || statement.children.first().is_some_and(|c| c.kind == "'return'");
    let delegates = text(sup) == "super"
        && dot.kind == "'.'"
        && call.kind == "methodCall"
        && text(callee) == name
        && plain;
    delegates.then(|| {
        let written = kids(arguments, "expressionList")
            .into_iter()
            .flat_map(|list| list.children.iter().filter(|c| c.kind != "','").map(text))
            .collect();
        (expression, written)
    })
}

/// The modifiers and annotations of a member, one text each.
fn modifier_texts(holder: &SyntaxNode) -> Vec<String> {
    kids(holder, "modifier").into_iter().map(text).collect()
}

/// Whether the declaration adds no annotation and no modifier that changes what the method does.
fn changes_nothing(holder: &SyntaxNode, method: &SyntaxNode) -> bool {
    let adds = modifier_texts(holder).iter().any(|modifier| {
        if modifier.starts_with('@') {
            let written = modifier[1..].split('(').next().unwrap_or_default();
            !PLAIN_ANNOTATIONS.contains(&written)
        } else {
            modifier == "final" || modifier == "synchronized"
        }
    });
    let annotated_return = kid(method, "typeTypeOrVoid")
        .is_some_and(|returned| all_descendants(returned).iter().any(|n| n.kind == "annotation"));
    !adds && !annotated_return
}

/// The access an override writes; none for package-private.
fn written_access(holder: &SyntaxNode) -> Option<Accessibility> {
    modifier_texts(holder).iter().find_map(|modifier| match modifier.as_str() {
        "public" => Some(Accessibility::Public),
        "protected" => Some(Accessibility::Protected),
        "private" => Some(Accessibility::Private),
        _ => None,
    })
}

/// What the file shows of the method that `super.x()` calls.
enum Base {
    /// A superclass of the file declares it.
    Declared(Accessibility),
    /// A superclass of the file declares the name with other parameter types, so the file alone
    /// does not tell which method is overridden.
    Unsettled,
}

/// The access of the overridden method as the superclasses the file declares show it, followed
/// from the class around the method; none when the file does not settle it.
fn base_in_file<'a>(
    root: &'a SyntaxNode,
    ancestors: &[&'a SyntaxNode],
    found: &Delegating<'_>,
) -> Option<Accessibility> {
    let mut next = superclass_of(root, ancestors);
    for _ in 0..MAX_DEPTH {
        let (class, outer) = next?;
        match declared_in(class, found) {
            Some(Base::Declared(access)) => return Some(access),
            Some(Base::Unsettled) => return None,
            None => next = extended(class).and_then(|written| resolve(root, &outer, &written)),
        }
    }
    None
}

/// What `class` itself declares of the method, when it declares an inheritable one of that name.
fn declared_in(class: &SyntaxNode, found: &Delegating<'_>) -> Option<Base> {
    let wanted = parameter_shapes(found.method);
    let mut same_arity = false;
    for holder in body_holders(class) {
        let Some(method) = member_method(holder).filter(|m| name(m) == found.name) else {
            continue;
        };
        let access = written_access(holder);
        let shapes = parameter_shapes(method);
        if access == Some(Accessibility::Private) || shapes.len() != wanted.len() {
            continue;
        }
        if shapes == wanted {
            return Some(Base::Declared(access.unwrap_or(Accessibility::Internal)));
        }
        same_arity = true;
    }
    same_arity.then_some(Base::Unsettled)
}

/// The method a member declares, when it declares one.
fn member_method(holder: &SyntaxNode) -> Option<&SyntaxNode> {
    let member = kid(holder, "memberDeclaration")?;
    kid(member, "methodDeclaration").or_else(|| {
        kid(member, "genericMethodDeclaration").and_then(|g| kid(g, "methodDeclaration"))
    })
}

/// The written parameter types without packages and type arguments, `[]` for each array level.
fn parameter_shapes(method: &SyntaxNode) -> Vec<String> {
    let dims = kid(method, "formalParameters").map_or_else(Vec::new, |list| {
        visits(list, &|k| k == "variableDeclaratorId")
            .iter()
            .map(|id| id.node.children.iter().filter(|c| c.kind == "'['").count())
            .collect::<Vec<_>>()
    });
    parameter_types(method)
        .iter()
        .zip(dims.into_iter().chain(std::iter::repeat(0)))
        .map(|(written, extra)| shape_of(written, extra))
        .collect()
}

/// The simple name of a written type with one `[]` for each array level, the variadic one and the
/// `extra` ones written after the name included.
fn shape_of(written: &str, extra: usize) -> String {
    let variadic = written.ends_with("...");
    let written = written.trim_end_matches("...");
    let outside = written.rsplit_once('>').map_or(written, |(_, after)| after);
    let levels = outside.matches("[]").count() + usize::from(variadic) + extra;
    let base = written.split(['<', '[']).next().unwrap_or_default();
    format!("{}{}", simple_name(base), "[]".repeat(levels))
}

/// The name segments of the class that `extends` names, without type arguments.
fn extended(class: &SyntaxNode) -> Option<Vec<String>> {
    if class.kind != "classDeclaration" {
        return None;
    }
    let after = class.children.iter().position(|c| c.kind == "'extends'")?;
    Some(segments(class.children.get(after + 1)?))
}

/// The name segments of a written type, without type arguments.
fn segments(written: &SyntaxNode) -> Vec<String> {
    if written.kind == "identifier" || written.kind == "typeIdentifier" {
        return vec![text(written)];
    }
    if written.kind == "typeArguments" || written.kind == "annotation" {
        return Vec::new();
    }
    written.children.iter().flat_map(segments).collect()
}

/// A declaration of the file with the nodes around it.
type Placed<'a> = (&'a SyntaxNode, Vec<&'a SyntaxNode>);

/// The superclass of the class, anonymous class or enum constant body around a method, when the
/// file declares it.
fn superclass_of<'a>(root: &'a SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<Placed<'a>> {
    let at = ancestors.iter().rposition(|node| {
        matches!(
            node.kind.as_str(),
            "classDeclaration"
                | "enumDeclaration"
                | "recordDeclaration"
                | "classCreatorRest"
                | "enumConstant"
        )
    })?;
    let around = &ancestors[..at];
    match ancestors[at].kind.as_str() {
        "classDeclaration" => resolve(root, around, &extended(ancestors[at])?),
        "classCreatorRest" => {
            let creator = around.last().filter(|c| c.kind == "creator")?;
            resolve(root, around, &segments(kid(creator, "createdName")?))
        }
        "enumConstant" => {
            let owner = around.iter().rposition(|n| n.kind == "enumDeclaration")?;
            Some((around[owner], around[..owner].to_vec()))
        }
        _ => None,
    }
}

/// The class that `written` names at a place with these ancestors, when the file declares it.
fn resolve<'a>(
    root: &'a SyntaxNode,
    ancestors: &[&'a SyntaxNode],
    written: &[String],
) -> Option<Placed<'a>> {
    let package = imports::package_of(root).unwrap_or_default();
    let dots: Vec<&str> = package.split('.').filter(|p| !p.is_empty()).collect();
    let qualified = !dots.is_empty()
        && written.len() > dots.len()
        && written.iter().zip(&dots).all(|(a, b)| a == b);
    let (first, rest) = written.get(if qualified { dots.len() } else { 0 }..)?.split_first()?;
    let lexical = if qualified { None } else { lexical_type(ancestors, first) };
    let (mut class, mut around) = lexical.or_else(|| Some((top_type(root, first)?, vec![root])))?;
    for part in rest {
        around.push(class);
        class = member_type(class, part)?;
    }
    Some((class, around))
}

/// The local or member type named `wanted` of the nearest block or type around a place.
fn lexical_type<'a>(ancestors: &[&'a SyntaxNode], wanted: &str) -> Option<Placed<'a>> {
    ancestors.iter().enumerate().rev().find_map(|(index, node)| {
        let class = if node.kind == "block" {
            local_type(node, wanted)
        } else {
            member_type(node, wanted)
        }?;
        Some((class, ancestors[..=index].to_vec()))
    })
}

/// Whether the facts show that the override overrides the method `super` calls, which has the
/// access the override writes. An overload of it overrides nothing, and a method of an anonymous,
/// local or enum constant class has no such fact.
fn inherits_same(
    root: &SyntaxNode,
    types: &UnitTypeFacts,
    found: &Delegating<'_>,
    access: Accessibility,
) -> bool {
    let Some(target) = types
        .call_target(&found.call.span)
        .filter(|t| t.name == found.name)
    else {
        return false;
    };
    target.accessibility == Some(access)
        && (access != Accessibility::Protected || in_package_of(root, target))
        && types
            .at(&found.method.span)
            .more
            .overrides
            .iter()
            .any(|overridden| same_method(overridden, target))
}

fn same_method(one: &CallTarget, other: &CallTarget) -> bool {
    one.name == other.name
        && one.declaring_type == other.declaring_type
        && one.parameters == other.parameters
}

/// Whether the declaring class is a top-level class of the package of the file, so a `protected`
/// override opens the method to no other package.
fn in_package_of(root: &SyntaxNode, target: &CallTarget) -> bool {
    let Some(declaring) = &target.declaring_type else {
        return false;
    };
    let package = imports::package_of(root).unwrap_or_default();
    if package.is_empty() {
        return !declaring.name.contains('.');
    }
    declaring
        .name
        .strip_prefix(&package)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|simple| !simple.contains('.'))
}
