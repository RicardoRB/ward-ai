//! A method that only calls the method it overrides. A `public` or `protected` override may widen
//! the access of the inherited method, so it is reported only when that method is known to have the
//! same access: from the superclass the file declares, or from the facts of the `super` call and of
//! the methods the override overrides.
use crate::domain::checks::file_types::{body_holders, local_type, member_type, top_type};
use crate::domain::checks::imports::import_declarations;
use crate::domain::checks::jnodes::{is_object, kids, name, parameter_types};
use crate::domain::checks::inheritance::override_signature::{Scope, Signature, Substitution, Ty};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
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
/// signature is the inherited one: an annotation, `final`, `synchronized`, a wider access, or
/// another type parameter, parameter or return type makes the override do something. A `throws`
/// clause cannot drop what `super` throws, so it does not count. A delegating `equals(Object)` or
/// `hashCode()` stays when the class also declares the other one and that one is not reported:
/// removing it would leave one of the pair.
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
    holder: &'a SyntaxNode,
    method: &'a SyntaxNode,
    name: String,
    /// The `super.<name>(...)` expression.
    call: &'a SyntaxNode,
}

fn useless(root: &SyntaxNode, types: &UnitTypeFacts, visit: &Visit<'_>) -> bool {
    removable(root, types, visit.node, &visit.ancestors) && !partner_stays(root, types, visit)
}

/// The two methods a class declares together or not at all.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Half {
    Equals,
    HashCode,
}

/// Which of the pair the member declares, matched as `equals-hash-code` matches them.
fn half_of(holder: &SyntaxNode) -> Option<Half> {
    let method = holder.child("memberDeclaration")?.child("methodDeclaration")?;
    let parameters = parameter_types(method);
    match name(method).as_str() {
        "equals" if parameters.len() == 1 && is_object(&parameters[0]) => Some(Half::Equals),
        "hashCode" if parameters.is_empty() => Some(Half::HashCode),
        _ => None,
    }
}

/// Whether the member is half of the pair and the class body declares the other half in a member
/// that is not removable on its own.
fn partner_stays(root: &SyntaxNode, types: &UnitTypeFacts, visit: &Visit<'_>) -> bool {
    let (Some(half), Some(body)) = (half_of(visit.node), visit.ancestors.last()) else {
        return false;
    };
    kids(body, "classBodyDeclaration").into_iter().any(|member| {
        half_of(member).is_some_and(|other| other != half)
            && !removable(root, types, member, &visit.ancestors)
    })
}

/// Whether the member on its own only delegates to the method it overrides.
fn removable<'a>(
    root: &'a SyntaxNode,
    types: &UnitTypeFacts,
    holder: &'a SyntaxNode,
    ancestors: &[&'a SyntaxNode],
) -> bool {
    let Some(found) = delegating_method(holder) else {
        return false;
    };
    if !changes_nothing(holder, found.method) {
        return false;
    }
    // Java forbids narrowing, so a method that writes no access overrides a package-private one.
    let access = written_access(holder).unwrap_or(Accessibility::Internal);
    match base_in_file(root, ancestors, &found) {
        Some(inherited) => inherited == access,
        None => inherits_same(root, types, &found, access),
    }
}

/// The method of a member that only delegates to `super`.
fn delegating_method(holder: &SyntaxNode) -> Option<Delegating<'_>> {
    let method = holder.child("methodDeclaration").or_else(|| {
        let member = holder.child("memberDeclaration")?;
        member.child("methodDeclaration").or_else(|| {
            member.child("genericMethodDeclaration").and_then(|g| g.child("methodDeclaration"))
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
    (arguments == names).then_some(Delegating { holder, method, name, call })
}

/// The expression and the arguments of the one `super.<name>(...)` statement that makes up `body`.
fn delegated_call<'a>(body: &'a SyntaxNode, name: &str) -> Option<(&'a SyntaxNode, Vec<String>)> {
    let block = body.child("block")?;
    let [_, wrapper, _] = block.children.as_slice() else {
        return None;
    };
    let statement = wrapper.children.first().filter(|c| c.kind == "statement")?;
    let expression = statement.child("expression")?;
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
        if let Some(annotation) = modifier.strip_prefix('@') {
            let written = annotation.split('(').next().unwrap_or_default();
            !PLAIN_ANNOTATIONS.contains(&written)
        } else {
            modifier == "final" || modifier == "synchronized"
        }
    });
    let annotated_return = method.child("typeTypeOrVoid")
        .is_some_and(|returned| all_descendants(returned).iter().any(|n| n.kind == "annotation"));
    let annotated_type_parameter = holder.child("memberDeclaration")
        .and_then(|member| member.child("genericMethodDeclaration"))
        .and_then(|generic| generic.child("typeParameters"))
        .is_some_and(|list| all_descendants(list).iter().any(|n| n.kind == "annotation"));
    !adds && !annotated_return && !annotated_type_parameter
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
    /// A superclass of the file declares it with the signature of the override.
    Declared(Accessibility),
    /// A superclass of the file declares the name, but the file does not show that the signature
    /// is the same.
    Unsettled,
}

/// The override whose inherited method is looked for.
struct Wanted<'a> {
    name: &'a str,
    parameters: usize,
    signature: Signature,
}

/// The access of the overridden method as the superclasses the file declares show it, followed
/// from the class around the method; none when the file does not settle it.
fn base_in_file<'a>(
    root: &'a SyntaxNode,
    ancestors: &[&'a SyntaxNode],
    found: &Delegating<'a>,
) -> Option<Accessibility> {
    let wanted = Wanted {
        name: &found.name,
        parameters: parameter_count(found.method),
        signature: Signature::read(Scope::at(ancestors), found.holder, found.method)?,
    };
    let mut next = superclass_of(root, ancestors);
    let mut substitution = Substitution::default();
    for _ in 0..MAX_DEPTH {
        let link = next?;
        substitution = substitution.of(link.class, link.arguments)?;
        let mut inside = link.outer.clone();
        inside.push(link.class);
        match declared_in(link.class, &inside, &wanted, &substitution) {
            Some(Base::Declared(access)) => return Some(access),
            Some(Base::Unsettled) => return None,
            None => next = extends_link(root, &link.outer, link.class),
        }
    }
    None
}

/// What `class` itself declares of the method, when it declares an inheritable one of that name.
/// `inside` are the ancestors of its members.
fn declared_in<'a>(
    class: &'a SyntaxNode,
    inside: &[&'a SyntaxNode],
    wanted: &Wanted<'_>,
    substitution: &Substitution,
) -> Option<Base> {
    let mut same_arity = false;
    for holder in body_holders(class) {
        let Some(method) = member_method(holder).filter(|m| name(m) == wanted.name) else {
            continue;
        };
        let access = written_access(holder);
        if access == Some(Accessibility::Private) || parameter_count(method) != wanted.parameters {
            continue;
        }
        let same = Signature::read(Scope::at(inside), holder, method)
            .is_some_and(|theirs| wanted.signature.matches(&theirs, substitution));
        if same {
            return Some(Base::Declared(access.unwrap_or(Accessibility::Internal)));
        }
        same_arity = true;
    }
    same_arity.then_some(Base::Unsettled)
}

fn parameter_count(method: &SyntaxNode) -> usize {
    method.child("formalParameters")
        .map_or(0, |list| visits(list, &|k| k == "formalParameter").len())
}

/// The method a member declares, when it declares one.
fn member_method(holder: &SyntaxNode) -> Option<&SyntaxNode> {
    let member = holder.child("memberDeclaration")?;
    member.child("methodDeclaration").or_else(|| {
        member.child("genericMethodDeclaration").and_then(|g| g.child("methodDeclaration"))
    })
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

/// A superclass that a class of the file names.
struct Link<'a> {
    class: &'a SyntaxNode,
    /// The nodes around `class`.
    outer: Vec<&'a SyntaxNode>,
    /// The type arguments written for it; none when they cannot be read.
    arguments: Option<Vec<Ty>>,
}

/// The link to `placed`, whose type arguments `written` holds, read among `at`.
fn link<'a>(placed: Placed<'a>, written: Option<&SyntaxNode>, at: &[&'a SyntaxNode]) -> Link<'a> {
    let arguments = written.map_or_else(|| Some(Vec::new()), |list| Scope::at(at).arguments(list));
    Link { class: placed.0, outer: placed.1, arguments }
}

/// The class that `class`, declared among `around`, extends, when the file declares it.
fn extends_link<'a>(
    root: &'a SyntaxNode,
    around: &[&'a SyntaxNode],
    class: &'a SyntaxNode,
) -> Option<Link<'a>> {
    let placed = resolve(root, around, &extended(class)?)?;
    let after = class.children.iter().position(|c| c.kind == "'extends'")?;
    let class_type = class
        .children
        .get(after + 1)
        .and_then(|ty| ty.child("classOrInterfaceType"))
        .and_then(|ty| ty.child("classType"))?;
    let written = class_type.children.last().filter(|c| c.kind == "typeArguments");
    let mut at = around.to_vec();
    at.push(class);
    Some(link(placed, written, &at))
}

/// The superclass of the class, anonymous class or enum constant body around a method, when the
/// file declares it.
fn superclass_of<'a>(root: &'a SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<Link<'a>> {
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
        "classDeclaration" => extends_link(root, around, ancestors[at]),
        "classCreatorRest" => {
            let creator = around.last().filter(|c| c.kind == "creator")?;
            let created = creator.child("createdName")?;
            let placed = resolve(root, around, &segments(created))?;
            // A diamond has no `typeArguments`: its own node gives no type, so it stays unread.
            let written = created.child("typeArgumentsOrDiamond")
                .map(|diamond| diamond.child("typeArguments").unwrap_or(diamond));
            Some(link(placed, written, around))
        }
        "enumConstant" => {
            let owner = around.iter().rposition(|n| n.kind == "enumDeclaration")?;
            Some(link((around[owner], around[..owner].to_vec()), None, around))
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
    let package = import_declarations::package_of(root).unwrap_or_default();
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
    let facts = types.at(&found.method.span);
    let mut overridden = facts
        .more
        .overrides
        .iter()
        .filter(|overridden| same_method(overridden, target))
        .peekable();
    target.accessibility == Some(access)
        && (access != Accessibility::Protected || in_package_of(root, target))
        && overridden.peek().is_some()
        && overridden.all(|each| each.body.same_signature)
}

/// Whether two targets are one method; a bridge method of a class file differs only in what it
/// returns.
fn same_method(one: &CallTarget, other: &CallTarget) -> bool {
    one.name == other.name
        && one.declaring_type == other.declaring_type
        && one.parameters == other.parameters
        && one.return_type == other.return_type
}

/// Whether the declaring class is a top-level class of the package of the file, so a `protected`
/// override opens the method to no other package.
fn in_package_of(root: &SyntaxNode, target: &CallTarget) -> bool {
    let Some(declaring) = &target.declaring_type else {
        return false;
    };
    let package = import_declarations::package_of(root).unwrap_or_default();
    if package.is_empty() {
        return !declaring.name.contains('.');
    }
    declaring
        .name
        .strip_prefix(&package)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|simple| !simple.contains('.'))
}
