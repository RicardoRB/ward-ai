//! Whether an array of bytes is what this code serialized: the content of a
//! `ByteArrayOutputStream` that nothing but an `ObjectOutputStream` wrote to, taken directly or
//! through methods of the same file.
use crate::domain::checks::bindings::{Binding, local_value, plain_name, resolve, unwrapped, uses, value_of};
use crate::domain::checks::calls::call_exempt::{arguments_of, call_on, call_taking, called_name};
use crate::domain::checks::jnodes::{kid, name, simple_name};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const BYTE_OUTPUT: &str = "java.io.ByteArrayOutputStream";
const OBJECT_OUTPUT: &str = "java.io.ObjectOutputStream";
/// The nodes between an argument of a call and the statement the call is: the expression list, the
/// arguments, the method call and the expression.
const CALL_DEPTH: usize = 4;
/// How many methods of the file the bytes are followed through.
const DEPTH: usize = 3;
/// What may be done with the byte stream beside writing objects to it.
const HARMLESS: [&str; 4] = ["toByteArray", "close", "flush", "size"];

/// The file, what is known about it, and how much deeper methods are followed.
#[derive(Clone, Copy)]
struct Look<'a> {
    root: &'a SyntaxNode,
    types: &'a UnitTypeFacts,
    depth: usize,
}

impl<'a> Look<'a> {
    fn deeper(self) -> Option<Self> {
        Some(Self {
            depth: self.depth.checked_sub(1)?,
            ..self
        })
    }
}

/// Whether `bytes`, read at `visit`, is what the code serialized.
pub(super) fn serialized_here<'a>(
    visit: &Visit<'a>,
    bytes: &'a SyntaxNode,
    types: &UnitTypeFacts,
) -> bool {
    let Some(root) = visit.ancestors.first().copied() else {
        return false;
    };
    let look = Look {
        root,
        types,
        depth: DEPTH,
    };
    holds_serialized(look, visit, bytes)
}

fn holds_serialized<'a>(look: Look, visit: &Visit<'a>, bytes: &'a SyntaxNode) -> bool {
    let value = unwrapped(value_of(visit, bytes));
    if called_name(value).as_deref() == Some("toByteArray") {
        return value
            .children
            .first()
            .is_some_and(|out| is_object_sink(look, visit, out));
    }
    helpers(look, value)
        .is_some_and(|methods| methods.iter().all(|method| returns_serialized(look, method)))
}

/// Whether `out` names a local byte stream that only object streams write to.
fn is_object_sink(look: Look, visit: &Visit, out: &SyntaxNode) -> bool {
    let Some(written) = plain_name(out) else {
        return false;
    };
    local_value(visit, out).is_some_and(|(first, scope)| {
        look.types
            .type_of(&first.span)
            .is_some_and(|ty| ty.name == BYTE_OUTPUT)
            && only_objects_written(look, scope, &written)
    })
}

/// Whether every use of the stream `written` below `scope` wraps it for objects or leaves its
/// content alone, and at least one wraps it.
fn only_objects_written(look: Look, scope: &SyntaxNode, written: &str) -> bool {
    let mut wrapped = false;
    let harmless = uses(scope, written).iter().all(|used| {
        let wraps = wraps_for_objects(look, used);
        wrapped |= wraps;
        wraps
            || only_null_checked(look, used)
            || call_on(used)
                .and_then(called_name)
                .is_some_and(|method| HARMLESS.contains(&method.as_str()))
    });
    harmless && wrapped
}

/// Whether the use is a `Objects.requireNonNull(..)` statement, which leaves the stream alone.
fn only_null_checked(look: Look, used: &Visit) -> bool {
    let dropped = used.ancestors.iter().rev().nth(CALL_DEPTH).is_some_and(|s| s.kind == "statement");
    dropped
        && call_taking(used)
            .and_then(|call| look.types.call_target(&call.span))
            .is_some_and(|target| {
                target.name == "requireNonNull"
                    && target
                        .declaring_type
                        .as_ref()
                        .is_some_and(|owner| owner.name == "java.util.Objects")
            })
}

/// Whether the use hands the stream to `new ObjectOutputStream(..)` or to a method of the file
/// that does.
fn wraps_for_objects(look: Look, used: &Visit) -> bool {
    let Some(call) = call_taking(used) else {
        return false;
    };
    if kid(call, "creator").is_some() {
        return look
            .types
            .type_of(&call.span)
            .is_some_and(|ty| ty.name == OBJECT_OUTPUT);
    }
    let at = arguments_of(call)
        .iter()
        .position(|argument| argument.span == used.node.span);
    let Some((methods, at)) = helpers(look, call).zip(at) else {
        return false;
    };
    methods
        .iter()
        .all(|method| wraps_parameter(look, method, at))
}

fn wraps_parameter(look: Look, method: &SyntaxNode, at: usize) -> bool {
    let parameter = parameters(method).get(at).cloned();
    look.deeper()
        .zip(parameter)
        .is_some_and(|(look, parameter)| only_objects_written(look, method, &parameter))
}

fn parameters(method: &SyntaxNode) -> Vec<String> {
    kid(method, "formalParameters")
        .map(|list| {
            all_descendants(list)
                .into_iter()
                .filter(|n| n.kind == "formalParameter")
                .filter_map(|p| kid(p, "variableDeclaratorId").map(text))
                .collect()
        })
        .unwrap_or_default()
}

/// The methods of this file that the call may run, by the type that declares the called method,
/// its name and its arguments; none when there is none.
fn helpers<'a>(look: Look<'a>, call: &SyntaxNode) -> Option<Vec<&'a SyntaxNode>> {
    let target = look.types.call_target(&call.span)?;
    let owner = simple_name(&target.declaring_type.as_ref()?.name).to_owned();
    let count = arguments_of(call).len();
    let found: Vec<&SyntaxNode> = visits(look.root, &|kind| kind == "methodDeclaration")
        .into_iter()
        .filter(|m| name(m.node) == target.name && parameters(m.node).len() == count)
        .filter(|m| declared_in(&m.ancestors, &owner))
        .map(|m| m.node)
        .collect();
    (!found.is_empty()).then_some(found)
}

fn declared_in(ancestors: &[&SyntaxNode], owner: &str) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|n| n.kind.ends_with("Declaration") && kid(n, "identifier").is_some())
        .is_some_and(|type_declaration| owner.rsplit('$').next() == Some(&name(type_declaration)))
}

/// Whether every `return` of the method gives serialized bytes.
fn returns_serialized(look: Look, method: &SyntaxNode) -> bool {
    let Some(look) = look.deeper() else {
        return false;
    };
    let returns: Vec<Visit> = visits(method, &|kind| kind == "statement")
        .into_iter()
        .filter(|v| kid(v.node, "'return'").is_some())
        .collect();
    !returns.is_empty()
        && returns.iter().all(|at| {
            kid(at.node, "expression")
                .is_some_and(|value| returned_serialized(look, at, value))
        })
}

/// Like [`holds_serialized`] for the value of a `return` inside a helper, where `at` knows only
/// the nodes below the method.
fn returned_serialized<'a>(look: Look, at: &Visit<'a>, value: &'a SyntaxNode) -> bool {
    let named = plain_name(value).and_then(|n| resolve(at, &n));
    matches!(named, None | Some(Binding::Local { .. })) && holds_serialized(look, at, value)
}
