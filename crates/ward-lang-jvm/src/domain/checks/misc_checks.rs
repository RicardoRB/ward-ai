//! Checks of format templates, log messages and conditionals passed to varargs methods.
use crate::domain::checks::calls::call_match::{call_arguments, need};
use super::scope::{assigned, library_type, referred};
use super::finder_checks::{Hit, TypedHitFind};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const THROWABLE: &str = "java.lang.Throwable";
const CONDITION_MARK: &str = "'?'";
const CONDITIONAL_PARTS: usize = 5;
const THEN: usize = 2;
const ELSE: usize = 4;
const LOG_MESSAGE_SLOTS: usize = 2;
const PRECONDITIONS: &str = "com.google.common.base.Preconditions";
const VERIFY: &str = "com.google.common.base.Verify";
const LOGGERS: [&str; 2] = ["org.slf4j.Logger", "org.apache.logging.log4j.Logger"];
const LEVELS: [&str; 6] = ["trace", "debug", "info", "warn", "error", "fatal"];

static LITERAL: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("^\"(?:[^\"\\\\]|\\\\.)*+\"$"));

fn is_literal(source: &str) -> bool {
    LITERAL.is_whole_match(source)
}

fn expressions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == EXPRESSION)
        .iter()
        .map(|visit| visit.node)
        .collect()
}

fn has_array(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&node.span)
        .is_some_and(|ty| ty.array_depth > 0)
}

/// The index of the template among the arguments of a Guava formatting method, by `type#name`.
fn template_index(key: &str) -> Option<usize> {
    match key {
        "com.google.common.base.Strings#lenientFormat" => Some(0),
        _ if [
            format!("{PRECONDITIONS}#checkArgument"),
            format!("{PRECONDITIONS}#checkState"),
            format!("{PRECONDITIONS}#checkNotNull"),
            format!("{VERIFY}#verify"),
            format!("{VERIFY}#verifyNotNull"),
        ]
        .contains(&key.to_owned()) =>
        {
            Some(1)
        }
        _ => None,
    }
}

/// What `lenient-format` reads.
#[must_use]
pub fn lenient_need() -> FactNeed {
    need()
}

/// A Guava template with a `%s` count other than the number of values; `{value}` is the
/// placeholders and `{max}` the values.
pub fn lenient_format() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| lenient_mismatch(call, types))
            .collect()
    })
}

fn lenient_mismatch(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<Hit> {
    let target = types.call_target(&call.span)?;
    let owner = target.declaring_type.as_ref()?;
    let index = template_index(&format!("{}#{}", owner.name, target.name))?;
    let arguments = call_arguments(call);
    let template = text(arguments.get(index)?);
    let values = arguments.len() - index - 1;
    let array = values == 1 && arguments.last().is_some_and(|a| has_array(a, types));
    if !is_literal(&template) || array {
        return None;
    }
    let placeholders = template.matches("%s").count();
    (placeholders != values)
        .then(|| Hit::with_limit(call.span, placeholders.to_string(), values.to_string()))
}

/// What `varargs-conditional` reads.
#[must_use]
pub fn conditional_need() -> FactNeed {
    need()
}

/// A varargs call whose last argument is a conditional of an array and a non-array.
pub fn varargs_conditional() -> super::finder_checks::TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| mixed_conditional(call, types))
            .collect()
    })
}

fn mixed_conditional(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<ward_analysis_api::domain::ir::Span> {
    let target = types.call_target(&call.span).filter(|t| t.is_varargs)?;
    let arguments = call_arguments(call);
    if arguments.len() != target.parameters.len() {
        return None;
    }
    let last = arguments.last()?;
    let parts = &last.children;
    let ternary = parts.len() == CONDITIONAL_PARTS && parts[1].kind == CONDITION_MARK;
    let arrays = |part: &SyntaxNode| types.type_of(&part.span).map(|ty| ty.array_depth > 0);
    (ternary
        && matches!(
            (arrays(&parts[THEN]), arrays(&parts[ELSE])),
            (Some(a), Some(b)) if a != b
        ))
    .then_some(last.span)
}

/// What `invalid-log-message-format` reads.
#[must_use]
pub fn log_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Members],
    )
}

/// An SLF4J or Log4j call whose `{}` count differs from its arguments; `{value}` says both.
pub fn invalid_log_message_format() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter_map(|visit| {
                log_mismatch(visit.node, types, || on_formatter(root, &visit.ancestors, visit.node))
            })
            .collect()
    })
}

fn is_log(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&call.span).is_some_and(|target| {
        target
            .declaring_type
            .as_ref()
            .is_some_and(|ty| LOGGERS.contains(&ty.name.as_str()))
            && LEVELS.contains(&target.name.as_str())
    })
}

/// Whether the call is on a variable or field that is declared with a logger of
/// `LogManager.getFormatterLogger` and assigned nothing else.
fn on_formatter(root: &SyntaxNode, ancestors: &[&SyntaxNode], call: &SyntaxNode) -> bool {
    let Some(receiver) = call.children.first().filter(|c| c.kind == EXPRESSION) else {
        return false;
    };
    let Some(found) = referred(root, ancestors, receiver) else {
        return false;
    };
    let Some(value) = found.value.map(text) else {
        return false;
    };
    let qualified = value.strip_prefix("org.apache.logging.log4j.");
    if !qualified.unwrap_or(&value).starts_with("LogManager.getFormatterLogger(") {
        return false;
    }
    let written = text(receiver);
    let name = written.rsplit('.').next().unwrap_or_default();
    (qualified.is_some() || library_type(root, "LogManager", "org.apache.logging.log4j.LogManager")) && !assigned(root, &found, name)
}

/// The conversions of `java.util.Formatter` that take an argument.
const CONVERSIONS: &str = "bBhHsScCdoxXeEfgGaA";

/// What the specifiers of a format string take.
enum Format {
    /// The number of arguments they reach.
    Takes(usize),
    /// A specifier that `java.util.Formatter` does not know.
    Unknown(String),
}

/// The arguments that a format string reaches: the next one for a plain specifier, the one of its
/// index for `%2$s`, and the one before it for `%<s`.
fn specifiers(message: &str) -> Format {
    let (mut next, mut highest) = (0, 0);
    let mut chars = message.chars();
    while let Some(character) = chars.next() {
        if character != '%' {
            continue;
        }
        match specifier(&mut chars) {
            Ok(Specifier::Literal) => {}
            Ok(Specifier::Indexed(at)) => highest = highest.max(at),
            // There is no argument before the first specifier to use again.
            Ok(Specifier::Previous) => highest = highest.max(1),
            Ok(Specifier::Next) => {
                next += 1;
                highest = highest.max(next);
            }
            Err(written) => return Format::Unknown(written),
        }
    }
    Format::Takes(highest)
}

/// Which argument one specifier takes.
enum Specifier {
    /// `%%` and `%n` take none.
    Literal,
    Next,
    Previous,
    Indexed(usize),
}

/// The specifier that follows a `%`, or the text of one that is not known.
fn specifier(chars: &mut std::str::Chars<'_>) -> Result<Specifier, String> {
    let mut written = String::from("%");
    let mut digits = String::new();
    let mut taken = Specifier::Next;
    let conversion = loop {
        let Some(c) = chars.next() else {
            return Err(written);
        };
        written.push(c);
        match c {
            '0'..='9' => {
                digits.push(c);
                continue;
            }
            '$' => taken = digits.parse().map_or(Specifier::Next, Specifier::Indexed),
            '<' => taken = Specifier::Previous,
            '-' | '#' | '+' | ' ' | ',' | '(' | '.' => {}
            other => break other,
        }
        digits.clear();
    };
    match conversion {
        '%' | 'n' => Ok(Specifier::Literal),
        't' | 'T' if chars.next().is_some_and(|part| part.is_ascii_alphabetic()) => Ok(taken),
        known if CONVERSIONS.contains(known) => Ok(taken),
        _ => Err(written),
    }
}

fn log_mismatch(call: &SyntaxNode, types: &UnitTypeFacts, on_formatter: impl FnOnce() -> bool) -> Option<Hit> {
    if !is_log(call, types) {
        return None;
    }
    let arguments = call_arguments(call);
    let at = arguments
        .iter()
        .take(LOG_MESSAGE_SLOTS)
        .position(|a| is_literal(&text(a)))?;
    let message = text(arguments[at]);
    let placeholders = if on_formatter() {
        match specifiers(&message) {
            Format::Takes(count) => count,
            Format::Unknown(written) => return Some(Hit::with(call.span, format!("unknown conversion {written}"))),
        }
    } else {
        unescaped_placeholders(&message)
    };
    let values = &arguments[at + 1..];
    if values.iter().any(|v| has_array(v, types)) || fits(placeholders, values, types) {
        return None;
    }
    Some(Hit::with(
        call.span,
        format!("{placeholders} placeholders, {} arguments", values.len()),
    ))
}

fn unescaped_placeholders(message: &str) -> usize {
    message
        .match_indices("{}")
        .filter(|(at, _)| !message[..*at].ends_with('\\'))
        .count()
}

fn fits(placeholders: usize, values: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    values.len() == placeholders
        || (values.len() == placeholders + 1 && values.last().is_some_and(|v| throwable(v, types)))
}

fn throwable(value: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .type_of(&value.span)
        .is_some_and(|ty| ty.name == THROWABLE)
        || types
        .members_of(&value.span)
        .is_some_and(|members| members.ancestors.iter().any(|a| a.name == THROWABLE))
}
