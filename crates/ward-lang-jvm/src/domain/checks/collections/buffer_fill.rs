//! Whether `array()` returns the content of a buffer and nothing else: a
//! `ByteBuffer.allocate(n).put...().array()` chain, or a local buffer of that kind, writes exactly
//! the `n` bytes it allocates, or a local buffer wraps an array that nothing else reaches it
//! through.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

/// How many bytes each `put` of a primitive writes.
const SHORT_BYTES: i64 = 2;
const INT_BYTES: i64 = 4;
const LONG_BYTES: i64 = 8;

const BUFFER: &str = "java.nio.ByteBuffer";
const EXPRESSION: &str = "expression";
const PLUS: &str = "'+'";
const LENGTH: &str = ".length";

/// A size as a sum of whole numbers and `name.length` terms.
#[derive(Default, PartialEq)]
struct Size {
    constant: i64,
    lengths: BTreeMap<String, i64>,
}

impl Size {
    fn add_constant(&mut self, bytes: i64) {
        self.constant += bytes;
    }

    fn add_length(&mut self, array: String) {
        *self.lengths.entry(array).or_default() += 1;
    }
}

fn receiver(call: &SyntaxNode) -> Option<&SyntaxNode> {
    call.children.first().filter(|part| part.kind == EXPRESSION)
}

/// The size of a capacity written as a sum of numbers and `array.length`, if it is one.
fn read_size(expression: &SyntaxNode, size: &mut Size) -> bool {
    if let [left, plus, right] = expression.children.as_slice()
        && plus.kind == PLUS
    {
        return read_size(left, size) && read_size(right, size);
    }
    let written = text(expression);
    if written.ends_with(LENGTH) {
        size.add_length(written);
        return true;
    }
    written
        .parse::<i64>()
        .map(|bytes| size.add_constant(bytes))
        .is_ok()
}

/// How many bytes a sequential `put` of the target writes, by its one parameter.
fn written(target: &CallTarget, call: &SyntaxNode, size: &mut Size) -> bool {
    let bytes = match target.name.as_str() {
        "putShort" | "putChar" => SHORT_BYTES,
        "putInt" | "putFloat" => INT_BYTES,
        "putLong" | "putDouble" => LONG_BYTES,
        "put" => 0,
        _ => return false,
    };
    let [parameter] = target.parameters.as_slice() else {
        return false;
    };
    if bytes > 0 {
        size.add_constant(bytes);
        return true;
    }
    match (parameter.name.as_str(), parameter.array_depth) {
        ("byte", 0) => {
            size.add_constant(1);
            true
        }
        ("byte", 1) => call_arguments(call).first().is_some_and(|argument| {
            size.add_length(format!("{}{LENGTH}", text(argument)));
            true
        }),
        _ => false,
    }
}

/// Whether `array_call`, a call of `array()`, ends a chain that starts at `ByteBuffer.allocate(n)`,
/// passes only through sequential puts, and writes exactly `n` bytes.
#[must_use]
pub fn array_of_filled_allocation(array_call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let mut written_size = Size::default();
    let mut current = receiver(array_call);
    while let Some(call) = current {
        let Some(target) = types.call_target(&call.span) else {
            return false;
        };
        if target.declaring_type.as_ref().is_none_or(|t| t.name != BUFFER) {
            return false;
        }
        if target.name == "allocate" {
            let mut capacity = Size::default();
            return call_arguments(call)
                .first()
                .is_some_and(|argument| read_size(argument, &mut capacity))
                && capacity == written_size;
        }
        if !written(target, call, &mut written_size) {
            return false;
        }
        current = receiver(call);
    }
    false
}

/// The initializer of a local variable that `statement` declares for `name`.
fn initializer<'a>(statement: &'a SyntaxNode, name: &str) -> Option<&'a SyntaxNode> {
    let declaration = statement.child("localVariableDeclaration")?;
    if declaration.child("identifier").is_some_and(|id| text(id) == name) {
        return declaration.child(EXPRESSION);
    }
    kids(declaration.child("variableDeclarators")?, "variableDeclarator")
        .into_iter()
        .find(|one| one.child("variableDeclaratorId").is_some_and(|id| text(id) == name))
        .and_then(|one| one.child("variableInitializer")?.child(EXPRESSION))
}

/// The name a chain of calls starts at, when it starts at a plain name.
fn chain_start(mut call: &SyntaxNode) -> Option<String> {
    while let Some(next) = receiver(call) {
        call = next;
    }
    call.child("primary").and_then(|primary| primary.child("identifier")).map(text)
}

fn mentions(node: &SyntaxNode, name: &str) -> usize {
    all_descendants(node).into_iter().filter(|n| n.kind == "IDENTIFIER" && text(n) == name).count()
}

/// Adds what the statement `name.put...(...)...;` writes; false for any other use of `name`.
fn puts(statement: &SyntaxNode, name: &str, types: &UnitTypeFacts, size: &mut Size) -> bool {
    let Some(chain) = statement.child("statement").and_then(|s| s.child(EXPRESSION)) else {
        return false;
    };
    if chain_start(chain).as_deref() != Some(name) || mentions(chain, name) != 1 {
        return false;
    }
    let mut current = chain;
    while let Some(inner) = receiver(current) {
        let of_buffer = types
            .call_target(&current.span)
            .filter(|target| target.declaring_type.as_ref().is_some_and(|t| t.name == BUFFER));
        if !of_buffer.is_some_and(|target| written(target, current, size)) {
            return false;
        }
        current = inner;
    }
    true
}

/// Whether `array_call` is made on a local buffer that only sequential puts have used, and either
/// they fill the allocation exactly or there are none and the buffer wraps one whole array.
#[must_use]
pub fn array_of_local_buffer(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(name) = receiver(visit.node).and_then(|from| from.child("primary")).and_then(|p| p.child("identifier")).map(text) else {
        return false;
    };
    let declared = visit.ancestors.iter().rev().filter(|a| a.kind == "block").find_map(|block| {
        let statements = kids(block, "blockStatement");
        let at = statements.iter().position(|s| initializer(s, &name).is_some())?;
        Some((statements, at))
    });
    let Some((statements, at)) = declared else {
        return false;
    };
    let Some(made) = initializer(statements[at], &name) else {
        return false;
    };
    let Some(target) = types.call_target(&made.span) else {
        return false;
    };
    if target.declaring_type.as_ref().is_none_or(|t| t.name != BUFFER) {
        return false;
    }
    let offset = visit.node.span.start_offset();
    let mut size = Size::default();
    let mut put = false;
    for statement in statements.iter().skip(at + 1) {
        if mentions(statement, &name) == 0 {
            continue;
        }
        // The statement that holds this call, and whatever else only asks for the array.
        let asks = all_descendants(statement)
            .into_iter()
            .filter(|n| n.kind == EXPRESSION && n.child("methodCall").is_some_and(|c| c.child("identifier").is_some_and(|i| text(i) == "array")))
            .filter(|n| chain_start(n).as_deref() == Some(name.as_str()))
            .count();
        if asks == mentions(statement, &name) {
            continue;
        }
        if statement.span.start_offset() > offset || !puts(statement, &name, types, &mut size) {
            return false;
        }
        put = true;
    }
    let arguments = call_arguments(made);
    match (target.name.as_str(), arguments.as_slice()) {
        ("wrap", [_]) => !put,
        ("allocate", [capacity]) => {
            let mut wanted = Size::default();
            read_size(capacity, &mut wanted) && wanted == size
        }
        _ => false,
    }
}
