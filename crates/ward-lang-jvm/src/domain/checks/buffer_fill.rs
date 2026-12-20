//! Whether a `ByteBuffer.allocate(n).put...().array()` chain writes exactly the `n` bytes it
//! allocates, so `array()` returns the content and nothing else.
use super::call_match::call_arguments;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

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
