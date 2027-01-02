//! Whether the code around a `buffer.array()` shows that the whole backing array is what it wants
//! or that it reads the bounds itself: the chain fills the array exactly, the same method reads
//! the offset, limit or position of the same buffer, or the array goes back to the pool it came
//! from.
use crate::domain::checks::declaration_sites::local_declaration;
use crate::domain::checks::collections::buffer_fill::{array_of_filled_allocation, array_of_local_buffer};
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::jnodes::kid;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";
const MEMBERS: [&str; 4] = [
    "methodDeclaration",
    "constructorDeclaration",
    "interfaceCommonBodyDeclaration",
    "classBodyDeclaration",
];
const BUFFER_TYPES: [&str; 2] = ["java.nio.Buffer", "java.nio.ByteBuffer"];
/// The calls that read where the content of a buffer lies in its array.
const BOUND_READS: [&str; 4] = ["arrayOffset", "limit", "position", "remaining"];
/// The names of the methods that give a value back to a pool.
const GIVE_BACKS: [&str; 6] = [
    "release",
    "recycle",
    "giveBack",
    "returnObject",
    "free",
    "offerBack",
];
/// The declarations of types, whose members a call with no receiver can name.
pub const TYPE_DECLARATIONS: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];
const OBJECT: &str = "java.lang.Object";

/// A buffer named by a variable or a field: its name and, for a local, where it is declared.
#[derive(PartialEq)]
struct Buffer {
    name: String,
    local: Option<Span>,
}

/// Whether the `array()` call of `visit` is accounted for.
#[must_use]
pub fn accounted_array(visit: &Visit, types: &UnitTypeFacts) -> bool {
    array_of_filled_allocation(visit.node, types)
        || array_of_local_buffer(visit, types)
        || given_back(visit, types)
        || bounds_read(visit, types)
}

/// The buffer a call is made on, when it is written as `name` or `this.name`.
fn buffer(call: &SyntaxNode, ancestors: &[&SyntaxNode]) -> Option<Buffer> {
    let receiver = call.children.first().filter(|part| part.kind == EXPRESSION)?;
    match receiver.children.as_slice() {
        [primary] if primary.kind == "primary" => {
            let name = text(kid(primary, "identifier")?);
            let local = local_declaration(&name, ancestors, call);
            Some(Buffer { name, local })
        }
        [owner, _, field] if field.kind == "identifier" && is_this(owner) => Some(Buffer {
            name: text(field),
            local: None,
        }),
        _ => None,
    }
}

fn is_this(expression: &SyntaxNode) -> bool {
    kid(expression, "primary").is_some_and(|primary| kid(primary, "'this'").is_some())
}

/// Whether the member that holds the call also reads the bounds of the same buffer.
fn bounds_read(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(at) = visit
        .ancestors
        .iter()
        .rposition(|node| MEMBERS.contains(&node.kind.as_str()))
    else {
        return false;
    };
    let Some(wanted) = buffer(visit.node, &visit.ancestors) else {
        return false;
    };
    let (outer, member) = (&visit.ancestors[..at], visit.ancestors[at]);
    visits(member, &|kind| kind == EXPRESSION)
        .into_iter()
        .filter(|read| types.call_target(&read.node.span).is_some_and(reads_bounds))
        .any(|read| {
            let ancestors: Vec<&SyntaxNode> = outer.iter().chain(&read.ancestors).copied().collect();
            buffer(read.node, &ancestors).is_some_and(|other| other == wanted)
        })
}

fn reads_bounds(target: &CallTarget) -> bool {
    target.parameters.is_empty()
        && BOUND_READS.contains(&target.name.as_str())
        && target
            .declaring_type
            .as_ref()
            .is_some_and(|owner| BUFFER_TYPES.contains(&owner.name.as_str()))
}

/// Whether the array is an argument of a method that takes a value back, on a receiver that also
/// hands such values out.
fn given_back(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(call) = visit
        .ancestors
        .iter()
        .rev()
        .find(|node| node.kind == EXPRESSION)
    else {
        return false;
    };
    let Some(index) = call_arguments(call)
        .iter()
        .position(|argument| argument.span == visit.node.span)
    else {
        return false;
    };
    let Some(target) = types.call_target(&call.span) else {
        return false;
    };
    if !GIVE_BACKS.contains(&target.name.as_str()) {
        return false;
    }
    match call.children.first().filter(|part| part.kind == EXPRESSION) {
        Some(receiver) => types
            .members_of(&receiver.span)
            .or_else(|| named_type(&visit.ancestors, target, types))
            .is_some_and(|members| {
                hands_out(members, target, index, || holds_arrays(receiver, types))
            }),
        None => own_type(&visit.ancestors, target, types)
            .is_some_and(|members| hands_out(members, target, index, || false)),
    }
}

/// The members of the enclosing type that a call with no receiver is made on: the innermost one
/// that has the called method.
fn own_type<'t>(
    ancestors: &[&SyntaxNode],
    target: &CallTarget,
    types: &'t UnitTypeFacts,
) -> Option<&'t TypeMembers> {
    ancestors
        .iter()
        .rev()
        .filter(|node| TYPE_DECLARATIONS.contains(&node.kind.as_str()))
        .filter_map(|node| types.members_of(&node.span))
        .find(|members| {
            all_methods(members).any(|method| {
                method.name == target.name && method.declaring_type == target.declaring_type
            })
        })
}

/// The members of the type of this file that declares a static method: the facts answer no
/// members for the name of a type written before a call.
fn named_type<'t>(
    ancestors: &[&SyntaxNode],
    target: &CallTarget,
    types: &'t UnitTypeFacts,
) -> Option<&'t TypeMembers> {
    let root = ancestors.first().filter(|_| target.is_static)?;
    visits(root, &|kind| TYPE_DECLARATIONS.contains(&kind))
        .into_iter()
        .filter_map(|declaration| types.members_of(&declaration.node.span))
        .find(|members| {
            members.methods.iter().any(|method| {
                method.name == target.name && method.declaring_type == target.declaring_type
            })
        })
}

fn all_methods(members: &TypeMembers) -> impl Iterator<Item = &CallTarget> {
    members
        .methods
        .iter()
        .chain(members.inherited_methods.iter())
}

/// Whether a type has a method with no parameter that returns the type of the
/// parameter at `index`. A parameter of a type variable erases to `Object`, so then the receiver
/// must also name a byte array as a type argument.
fn hands_out(
    members: &TypeMembers,
    target: &CallTarget,
    index: usize,
    holds_arrays: impl Fn() -> bool,
) -> bool {
    let Some(taken) = target.parameters.get(index) else {
        return false;
    };
    if taken.name == OBJECT && taken.array_depth == 0 && !holds_arrays() {
        return false;
    }
    all_methods(members)
        .filter(|method| !declared_by_object(method))
        .any(|method| method.parameters.is_empty() && returns(method, taken))
}

/// `Object.clone` returns the type every type variable erases to, and hands nothing out.
fn declared_by_object(method: &CallTarget) -> bool {
    method
        .declaring_type
        .as_ref()
        .is_some_and(|owner| owner.name == OBJECT)
}

fn returns(method: &CallTarget, taken: &TypeRef) -> bool {
    method
        .return_type
        .as_ref()
        .is_some_and(|ty| ty.name == taken.name && ty.array_depth == taken.array_depth)
}

fn holds_arrays(receiver: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&receiver.span)
        .is_some_and(|ty| ty.arguments.iter().any(|arg| arg.name == "byte" && arg.array_depth == 1))
}
