//! Calls that fail whatever happens at run time, as Error Prone's AlwaysThrows reports them: a
//! `java.time` `parse`, `UUID.fromString` or `ByteString.fromHex` of a constant text that does not
//! parse, an `Instant` moved by a `Period` of months or years, and `ImmutableMap.of` or
//! `ImmutableBiMap.of` with a repeated constant key. Chains of `ImmutableMap.Builder.put` are not
//! checked. A call whose target or argument constants are unknown is never reported.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use crate::domain::checks::dates::time_parse;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const CALL_PARTS: usize = 3;
const FAIL: &str = "This call will fail at runtime with a ";
const MAP: &str = "com.google.common.collect.ImmutableMap";
const BIMAP: &str = "com.google.common.collect.ImmutableBiMap";
const INSTANT: &str = "java.time.Instant";
const PERIOD: &str = "java.time.Period";
const UUID_LENGTH: usize = 36;
const UUID_DASHES: usize = 4;
const LONG_HEX_DIGITS: usize = 16;

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Constant],
    )
}

/// A call expression with the method it resolves to.
struct Site<'a> {
    target: &'a CallTarget,
    arguments: Vec<&'a SyntaxNode>,
    types: &'a UnitTypeFacts,
}

impl<'a> Site<'a> {
    fn of(node: &'a SyntaxNode, types: &'a UnitTypeFacts) -> Option<Self> {
        let parts = &node.children;
        if node.kind != EXPRESSION || parts.len() != CALL_PARTS || parts[2].kind != "methodCall" {
            return None;
        }
        Some(Self {
            target: types.call_target(&node.span)?,
            arguments: call_arguments(node),
            types,
        })
    }

    fn owner(&self) -> &str {
        self.target
            .declaring_type
            .as_ref()
            .map_or("", |owner| owner.name.as_str())
    }

    fn is(&self, declaring: &str, name: &str, is_static: bool) -> bool {
        self.owner() == declaring && self.target.name == name && self.target.is_static == is_static
    }

    fn constant(&self, index: usize) -> Option<&'a ConstantValue> {
        self.types.constant(&self.arguments.get(index)?.span)
    }

    fn text(&self, index: usize) -> Option<&'a str> {
        match self.constant(index)? {
            ConstantValue::Text(text) => Some(text),
            _ => None,
        }
    }

    fn argument_call(&self, index: usize) -> Option<Site<'a>> {
        Self::of(self.arguments.get(index)?, self.types)
    }
}

/// The finder of an always-throws check.
pub fn always_throws() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter_map(|visit| {
                let site = Site::of(visit.node, types)?;
                Some(Hit::with(visit.node.span, reason(&site)?))
            })
            .collect()
    })
}

fn reason(site: &Site<'_>) -> Option<String> {
    time(site)
        .or_else(|| uuid(site))
        .or_else(|| hex(site))
        .or_else(|| instant(site))
        .or_else(|| duplicates(site))
}

/// Why `Type.parse(constant)` of a `java.time` type fails, when it does.
fn time(site: &Site<'_>) -> Option<String> {
    let owner = site.owner();
    if !owner.starts_with("java.time.") || !site.is(owner, "parse", true) {
        return None;
    }
    let text = site.text(0)?;
    (!time_parse::accepts(owner, text)).then(|| format!("{FAIL}DateTimeParseException"))
}

fn uuid(site: &Site<'_>) -> Option<String> {
    if !site.is("java.util.UUID", "fromString", true) {
        return None;
    }
    uuid_failure(site.text(0)?).map(|class| format!("{FAIL}{class}"))
}

/// The exception class `UUID.fromString` throws for `text`, when it throws.
fn uuid_failure(text: &str) -> Option<&'static str> {
    let pieces: Vec<&str> = text.split('-').collect();
    if text.encode_utf16().count() > UUID_LENGTH || pieces.len() != UUID_DASHES + 1 {
        return Some("IllegalArgumentException");
    }
    pieces
        .iter()
        .any(|piece| !hex_long(piece))
        .then_some("NumberFormatException")
}

/// Whether `Long.parseLong(piece, 16)` accepts the piece.
fn hex_long(piece: &str) -> bool {
    let digits = piece.strip_prefix('+').unwrap_or(piece);
    let significant = digits.trim_start_matches('0');
    let overflows = significant.len() > LONG_HEX_DIGITS
        || (significant.len() == LONG_HEX_DIGITS && significant.starts_with(['8', '9', 'a', 'b', 'c', 'd', 'e', 'f', 'A', 'B', 'C', 'D', 'E', 'F']));
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit()) && !overflows
}

fn hex(site: &Site<'_>) -> Option<String> {
    if !site.is("com.google.protobuf.ByteString", "fromHex", true) {
        return None;
    }
    let text = site.text(0)?;
    let invalid = text.encode_utf16().count() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit());
    invalid.then(|| format!("{FAIL}NumberFormatException"))
}

/// Why `instant.plus(Period.ofMonths(n))` fails, when it is that call.
fn instant(site: &Site<'_>) -> Option<String> {
    let moves = site.target.name == "plus" || site.target.name == "minus";
    if site.owner() != INSTANT || !moves || site.target.is_static {
        return None;
    }
    let amount = site.argument_call(0)?;
    let unsupported = amount.target.name == "ofMonths" || amount.target.name == "ofYears";
    (amount.target.is_static && amount.owner() == PERIOD && unsupported).then(|| {
        format!(
            "{FAIL}UnsupportedTemporalTypeException: Instant does not support {}",
            amount.target.name
        )
    })
}

/// Why `ImmutableMap.of(k, v, ...)` fails on a repeated constant key.
fn duplicates(site: &Site<'_>) -> Option<String> {
    let map = site.is(MAP, "of", true);
    let bimap = site.is(BIMAP, "of", true);
    if !map && !bimap {
        return None;
    }
    let values = if bimap { constants(site, 1) } else { Vec::new() };
    repeated(&constants(site, 0))
        .or_else(|| repeated(&values))
        .map(|repeat| {
            format!(
                "This ImmutableMap construction will throw (or have known duplicates overwritten) due to duplicates: {}",
                shown(repeat)
            )
        })
}

fn constants<'a>(site: &Site<'a>, offset: usize) -> Vec<&'a ConstantValue> {
    (offset..site.arguments.len())
        .step_by(2)
        .filter_map(|index| site.constant(index))
        .collect()
}

fn repeated<'a>(constants: &[&'a ConstantValue]) -> Option<&'a ConstantValue> {
    constants
        .iter()
        .enumerate()
        .find(|(index, constant)| constants[..*index].contains(constant))
        .map(|(_, constant)| *constant)
}

fn shown(constant: &ConstantValue) -> String {
    match constant {
        ConstantValue::Text(text) => text.clone(),
        ConstantValue::Bool(flag) => flag.to_string(),
        ConstantValue::Long(number) => number.to_string(),
        ConstantValue::Double(number) => format!("{number:?}"),
    }
}
