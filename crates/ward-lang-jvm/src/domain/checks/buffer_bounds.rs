//! Whether the code around a `buffer.array()` shows that the whole backing array is what it wants
//! or that it reads the bounds itself: the chain fills the array exactly, the same method reads
//! the offset, limit or position of the same buffer, or the array goes back to the pool it came
//! from.
use super::bindings::local_declaration;
use super::buffer_fill::array_of_filled_allocation;
use super::call_match::call_arguments;
use super::jnodes::kid;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};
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
    let receiver = call.children.first().filter(|part| part.kind == EXPRESSION);
    GIVE_BACKS.contains(&target.name.as_str())
        && receiver.is_some_and(|receiver| hands_out(receiver, target, index, types))
}

/// Whether the type of `receiver` has a method with no parameter that returns the type of the
/// parameter at `index`. A parameter of a type variable erases to `Object`, so then the receiver
/// must also name a byte array as a type argument.
fn hands_out(receiver: &SyntaxNode, target: &CallTarget, index: usize, types: &UnitTypeFacts) -> bool {
    let Some(taken) = target.parameters.get(index) else {
        return false;
    };
    if taken.name == OBJECT && taken.array_depth == 0 && !holds_arrays(receiver, types) {
        return false;
    }
    types.members_of(&receiver.span).is_some_and(|members| {
        members
            .methods
            .iter()
            .chain(members.inherited_methods.iter())
            .filter(|method| !declared_by_object(method))
            .any(|method| method.parameters.is_empty() && returns(method, taken))
    })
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
