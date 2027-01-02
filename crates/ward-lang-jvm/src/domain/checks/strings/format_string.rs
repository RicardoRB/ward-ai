//! The `format-string` check: a format literal against the arguments given for it.
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::strings::format_constants;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{ConstantValue, FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// The group of the format specifier that holds the conversion.
const CONVERSION_GROUP: usize = 5;

const EXPRESSION: &str = "expression";
const VALID: &str = "bhscdoxefgat";
const LOCALE: &str = "java.util.Locale";
const NOT_INTEGRAL: [&str; 9] = [
    "java.lang.String",
    "boolean",
    "java.lang.Boolean",
    "double",
    "float",
    "java.lang.Double",
    "java.lang.Float",
    "char",
    "java.lang.Character",
];
const NOT_DECIMAL: [&str; 13] = [
    "java.lang.String",
    "int",
    "long",
    "short",
    "byte",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "boolean",
    "java.lang.Boolean",
    "char",
    "java.lang.Character",
];

struct Spec {
    conversion: String,
    index: usize,
    relative: bool,
}

impl Spec {
    fn sequential(&self) -> bool {
        self.index == 0 && !self.relative
    }
}

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

/// A format specifier.
static SPECIFIER: LazyLock<Builtin> =
    LazyLock::new(|| pattern("%(\\d+\\$)?([-#+ 0,(<]*)(\\d+)?(\\.\\d+)?([tT]?[a-zA-Z%])"));

fn specifiers(format: &str) -> Vec<Spec> {
    SPECIFIER
        .captures_all(format)
        .iter()
        .filter(|found| !matches!(found.text(5), "%" | "n"))
        .map(|found| {
            let explicit = found.text(1);
            let index = explicit
                .strip_suffix('$')
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            Spec {
                conversion: found.text(CONVERSION_GROUP).to_owned(),
                index,
                relative: found.text(2).contains('<'),
            }
        })
        .collect()
}

fn unknown(specs: &[Spec]) -> Option<String> {
    specs
        .iter()
        .map(|s| s.conversion.as_str())
        .find(|c| c.len() == 1 && !VALID.contains(&c.to_lowercase()))
        .map(|c| format!("the conversion %{c} does not exist"))
}

fn mismatch(conversion: &str, index: usize, types: &[Option<TypeRef>]) -> Option<String> {
    let ty = types.get(index)?.as_ref()?;
    let shown = if ty.array_depth == 0 {
        ty.name.as_str()
    } else {
        ""
    };
    let lower = conversion.to_lowercase();
    let bad = ["d", "o", "x"].contains(&lower.as_str()) && NOT_INTEGRAL.contains(&shown)
        || ["e", "f", "g", "a"].contains(&lower.as_str()) && NOT_DECIMAL.contains(&shown);
    bad.then(|| format!("the conversion %{conversion} does not accept a {shown}"))
}

fn mismatches(specs: &[Spec], types: &[Option<TypeRef>]) -> Option<String> {
    specs
        .iter()
        .filter(|s| s.sequential())
        .enumerate()
        .find_map(|(index, s)| mismatch(&s.conversion, index, types))
}

fn count(specs: &[Spec], given: usize) -> Option<String> {
    let sequential = specs.iter().filter(|s| s.sequential()).count();
    if sequential < specs.len() {
        let highest = specs.iter().map(|s| s.index).max().unwrap_or(0);
        return (highest > given).then(|| "the format refers to a missing argument".to_owned());
    }
    if sequential > given {
        return Some(format!(
            "the format needs {sequential} arguments but {given} are given"
        ));
    }
    (sequential < given)
        .then(|| format!("the format uses {sequential} arguments but {given} are given"))
}

fn fault(format: &str, types: &[Option<TypeRef>]) -> Option<String> {
    let specs = specifiers(format);
    unknown(&specs)
        .or_else(|| mismatches(&specs, types))
        .or_else(|| count(&specs, types.len()))
}

/// What `format-string` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Constant],
    )
}

/// Where the format is among the arguments, and its source text.
struct Format {
    index: usize,
    text: String,
}

/// A string literal, with its content.
static LITERAL: LazyLock<Builtin> =
    LazyLock::new(|| pattern("^\"((?:[^\"\\\\]|\\\\.)*+)\"$"));

/// The value of an argument that is a literal, a constant the type facts give, or a final field of
/// the file that holds literals.
fn value_of(
    argument: &SyntaxNode,
    types: &UnitTypeFacts,
    fields: &BTreeMap<String, String>,
) -> Option<String> {
    let written = text(argument);
    if let Some(literal) = LITERAL.whole_captures(&written) {
        return Some(literal.text(1).to_owned());
    }
    match types.constant(&argument.span) {
        Some(ConstantValue::Text(constant)) => Some(constant.clone()),
        _ => fields.get(&written).cloned(),
    }
}

/// The format is the first argument, or the second one after a `Locale`, when its value is known.
/// A first argument that is none of these nor a `Locale` is an expression whose value this check
/// does not know, so no later literal is taken for the format.
fn format_of(
    arguments: &[&SyntaxNode],
    types: &UnitTypeFacts,
    fields: &BTreeMap<String, String>,
) -> Option<Format> {
    let first = arguments.first()?;
    if let Some(text) = value_of(first, types, fields) {
        return Some(Format { index: 0, text });
    }
    let locale_first = types
        .type_of(&first.span)
        .is_some_and(|ty| ty.name == LOCALE);
    let second = arguments.get(1).filter(|_| locale_first)?;
    value_of(second, types, fields).map(|text| Format { index: 1, text })
}

/// Reports a call of a formatting method whose literal format does not fit its arguments.
pub fn format_string(declaring: BTreeSet<String>, names: BTreeSet<String>) -> TypedHitFind {
    Box::new(move |root, types: &UnitTypeFacts| {
        let fields = format_constants::of(root);
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| {
                let call = visit.node;
                let target = types.call_target(&call.span)?;
                let owner = target.declaring_type.as_ref()?;
                if !declaring.contains(&owner.name) || !names.contains(&target.name) {
                    return None;
                }
                let mut arguments = call_arguments(call);
                let format = if target.name == "formatted" {
                    // `format.formatted(args)`: the receiver is the format, every argument a value.
                    let receiver = call.children.first().filter(|c| c.kind == EXPRESSION)?;
                    arguments.insert(0, receiver);
                    Format {
                        index: 0,
                        text: value_of(receiver, types, &fields)?,
                    }
                } else {
                    format_of(&arguments, types, &fields)?
                };
                let values: Vec<Option<TypeRef>> = arguments[format.index + 1..]
                    .iter()
                    .map(|v| types.type_of(&v.span).cloned())
                    .collect();
                if values.len() == 1 && values[0].as_ref().is_some_and(|t| t.array_depth > 0) {
                    return None;
                }
                fault(&format.text, &values).map(|found| Hit::with(call.span, found))
            })
            .collect()
    })
}
