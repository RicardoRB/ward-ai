//! The JDK methods whose declared parameter is a type argument of their receiver, so that
//! `list.add(date)` on a `List<Date>` hands a `Date` to a `Date` parameter. The type facts erase
//! such a parameter to `Object`. A method is in the table by the resolved type that declares it
//! and its name, never by how the call is written.
use crate::domain::checks::dates::date_boundary::is_date;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};

const ELEMENT_HOLDERS: [&str; 11] = [
    "java.util.Collection",
    "java.util.List",
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.Set",
    "java.util.HashSet",
    "java.util.TreeSet",
    "java.util.Queue",
    "java.util.Deque",
    "java.util.ArrayDeque",
    "java.util.ListIterator",
];
const ELEMENT_METHODS: [&str; 7] = [
    "add", "set", "addFirst", "addLast", "offer", "offerFirst", "offerLast",
];
const VALUE_HOLDERS: [&str; 2] = [
    "java.lang.ThreadLocal",
    "java.util.concurrent.atomic.AtomicReference",
];
const MAPS: [&str; 5] = [
    "java.util.Map",
    "java.util.HashMap",
    "java.util.LinkedHashMap",
    "java.util.TreeMap",
    "java.util.concurrent.ConcurrentHashMap",
];
const MAP_METHODS: [&str; 2] = ["put", "putIfAbsent"];

/// Whether the argument at `at` of the call is a type argument that is `Date`.
pub(super) fn element_is_date(
    call: &SyntaxNode,
    target: &CallTarget,
    at: usize,
    types: &UnitTypeFacts,
) -> bool {
    let Some(receiver) = call
        .children
        .first()
        .filter(|c| c.kind == "expression")
        .and_then(|receiver| types.type_of(&receiver.span))
        .filter(|receiver| receiver.name.starts_with("java."))
    else {
        return false;
    };
    argument_of_type(target, at)
        .and_then(|of| receiver.arguments.get(of))
        .is_some_and(|ty| is_date(ty, 0))
}

/// Which type argument of the receiver the parameter at `at` is declared to be.
fn argument_of_type(target: &CallTarget, at: usize) -> Option<usize> {
    let owner = target.declaring_type.as_ref()?.name.as_str();
    let method = target.name.as_str();
    let last = at + 1 == target.parameters.len();
    if MAPS.contains(&owner) {
        return (MAP_METHODS.contains(&method) && target.parameters.len() == 2).then_some(at);
    }
    let element = ELEMENT_HOLDERS.contains(&owner) && ELEMENT_METHODS.contains(&method);
    let value = VALUE_HOLDERS.contains(&owner) && method == "set";
    (last && (element || value)).then_some(0)
}
