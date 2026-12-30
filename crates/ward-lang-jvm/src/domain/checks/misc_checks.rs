//! Checks of format templates, log messages and conditionals passed to varargs methods.
use super::call_match::{call_arguments, need};
use super::scope::{assigned, library_type, referred};
use super::support::{Hit, TypedHitFind};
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
pub fn varargs_conditional() -> super::support::TypedFind {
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
                let formatter = on_formatter(root, &visit.ancestors, visit.node);
                log_mismatch(visit.node, types, formatter)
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
    let value = match value.strip_prefix("org.apache.logging.log4j.") {
        Some(rest) => rest,
        None if library_type(root, "LogManager", "org.apache.logging.log4j.LogManager") => &value,
        None => return false,
    };
    let written = text(receiver);
    let name = written.rsplit('.').next().unwrap_or_default();
    value.starts_with("LogManager.getFormatterLogger(") && !assigned(root, &found, name)
}

/// The arguments that the format specifiers of a message take; none for a message with an indexed
/// or relative specifier, which the count does not give.
fn specifiers(message: &str) -> Option<usize> {
    let mut count = 0;
    let mut rest = message;
    while let Some(at) = rest.find('%') {
        rest = &rest[at + 1..];
        let specifier = rest.trim_start_matches(|c: char| "-#+ 0,(.".contains(c) || c.is_ascii_digit());
        match specifier.chars().next() {
            Some('$' | '<') => return None,
            Some('%' | 'n') => {}
            Some(_) => count += 1,
            None => break,
        }
        rest = specifier.get(1..).unwrap_or_default();
    }
    Some(count)
}

fn log_mismatch(call: &SyntaxNode, types: &UnitTypeFacts, formatter: bool) -> Option<Hit> {
    if !is_log(call, types) {
        return None;
    }
    let arguments = call_arguments(call);
    let at = arguments
        .iter()
        .take(LOG_MESSAGE_SLOTS)
        .position(|a| is_literal(&text(a)))?;
    let message = text(arguments[at]);
    let placeholders = if formatter {
        specifiers(&message)?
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
