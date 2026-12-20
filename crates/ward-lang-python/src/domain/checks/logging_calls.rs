//! Logging calls inside and outside `except` bodies, their conversions and their `extra` keys.
use crate::domain::syntax::ASSIGNMENT_PARTS;
use super::helpers::{of_kinds, unwrap_any};
use super::support::Hit;
use super::statement_readers::{imports, is_token, call_arguments, MethodCall, method_call};
use crate::domain::fstring;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The children of the head of `except Error as name`: the keyword, the type, `as` and the name.
const EXCEPT_AS_PARTS: usize = 4;
/// The children of one entry of a dictionary display: the key, the colon and the value.
const DICT_ENTRY_PARTS: usize = 3;

const LEVELS: [&str; 9] = ["debug", "info", "warning", "warn", "error", "critical", "fatal", "exception", "log"];
const LOGGERS: [&str; 7] = ["logging", "log", "logger", "_logger", "LOGGER", "LOG", "_log"];
const RECORD_ATTRIBUTES: [&str; 23] = [
    "name", "msg", "args", "levelname", "levelno", "pathname", "filename", "module", "exc_info", "exc_text", "stack_info",
    "lineno", "funcName", "created", "msecs", "relativeCreated", "thread", "threadName", "processName", "process",
    "taskName", "message", "asctime",
];

struct LogCall<'t> {
    node: &'t SyntaxNode,
    call: MethodCall<'t>,
}

/// The calls of a logger method; empty in a file that does not import `logging`.
fn log_calls(root: &SyntaxNode) -> Vec<LogCall<'_>> {
    if !imports(root, "logging") {
        return Vec::new();
    }
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter_map(|visit| {
            let call = method_call(visit.node)?;
            let words: Vec<String> = call.receiver.iter().flat_map(|part| leaves(part)).map(text).collect();
            let named = words.last().is_some_and(|last| LOGGERS.contains(&last.as_str()));
            let factory = words.last().is_some_and(|last| last == ")") && words.iter().any(|word| word == "getLogger");
            ((named || factory) && LEVELS.contains(&call.method.as_str())).then_some(LogCall { node: visit.node, call })
        })
        .collect()
}

/// The `except` clauses with the body they run.
fn handlers(root: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .flat_map(|visit| {
            let kids = &visit.node.children;
            kids.iter()
                .enumerate()
                .filter(|(_, clause)| clause.kind == "except_clause")
                .filter_map(|(at, clause)| Some((clause, kids.get(at + 2)?)))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The byte range of the statements of a block; the span of the block node itself is only its
/// first token.
fn statements_range(block: &SyntaxNode) -> (usize, usize) {
    let kept = block.children.iter().filter(|c| !matches!(c.kind.as_str(), "NEWLINE" | "INDENT" | "DEDENT"));
    kept.fold((usize::MAX, 0), |(from, to), c| (from.min(c.span.start_offset()), to.max(c.span.end_offset())))
}

fn within(block: &SyntaxNode, inner: Span) -> bool {
    let (from, to) = statements_range(block);
    from <= inner.start_offset() && inner.end_offset() <= to
}

fn in_handler(handlers: &[(&SyntaxNode, &SyntaxNode)], node: &SyntaxNode) -> bool {
    handlers.iter().any(|(_, body)| within(body, node.span))
}

fn has_exc_info(call: &MethodCall<'_>) -> bool {
    call.arguments.iter().any(|argument| text(argument).starts_with("exc_info="))
}

/// An `error` call inside an `except` body that leaves out the traceback.
#[must_use]
pub fn error_instead_of_exception(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let handlers = handlers(root);
    log_calls(root)
        .into_iter()
        .filter(|l| l.call.method == "error" && !has_exc_info(&l.call) && in_handler(&handlers, l.node))
        .map(|l| Hit::at(l.node.span))
        .collect()
}

/// A call of `exception` outside every `except` body.
#[must_use]
pub fn log_exception_outside_except_handler(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let handlers = handlers(root);
    log_calls(root)
        .into_iter()
        .filter(|l| l.call.method == "exception" && !in_handler(&handlers, l.node))
        .map(|l| Hit::at(l.node.span))
        .collect()
}

/// A logging call with `exc_info=True` outside every `except` body.
#[must_use]
pub fn exc_info_outside_except_handler(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let handlers = handlers(root);
    log_calls(root)
        .into_iter()
        .filter(|l| l.call.arguments.iter().any(|a| text(a) == "exc_info=True") && !in_handler(&handlers, l.node))
        .map(|l| Hit::at(l.node.span))
        .collect()
}

fn mentions(argument: &SyntaxNode, name: &str) -> bool {
    leaves(argument).into_iter().any(|leaf| match leaf.kind.as_str() {
        "NAME" => text(leaf) == name,
        "STRING" => {
            let token = text(leaf);
            fstring::is_f_string(&token)
                && fstring::names(&token.chars().collect::<Vec<_>>()).iter().any(|used| used.name == name)
        }
        _ => false,
    })
}

/// An `exception` call inside a handler whose arguments name the caught exception, which the
/// traceback already holds.
#[must_use]
pub fn verbose_log_message(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let calls = log_calls(root);
    handlers(root)
        .into_iter()
        .filter_map(|(clause, body)| {
            let [_, _, as_word, name] = clause.children.as_slice().get(..EXCEPT_AS_PARTS)? else { return None };
            is_token(as_word, "as").then(|| (text(name), body))
        })
        .flat_map(|(name, body)| {
            calls
                .iter()
                .filter(|l| l.call.method == "exception" && within(body, l.node.span))
                .filter(|l| l.call.arguments.iter().any(|a| mentions(a, &name)))
                .map(|l| Hit::at(l.node.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn conversion_call(argument: &SyntaxNode) -> bool {
    let call = unwrap_any(argument);
    let [name, trailer] = call.children.as_slice() else { return false };
    call.kind == "atom_expr"
        && ["str", "repr", "ascii"].contains(&text(name).as_str())
        && call_arguments(trailer).is_some_and(|arguments| arguments.len() == 1)
}

/// A conversion to text of a logging argument that the format string would apply when needed.
#[must_use]
pub fn logging_eager_conversion(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    log_calls(root)
        .into_iter()
        .filter(|l| l.call.method != "log")
        .filter(|l| l.call.arguments.first().is_some_and(|format| unwrap_any(format).kind == "STRING"))
        .flat_map(|l| {
            l.call.arguments.iter().skip(1).filter(|a| conversion_call(a)).map(|a| Hit::at(a.span)).collect::<Vec<_>>()
        })
        .collect()
}

fn clashing_keys(extra: &SyntaxNode) -> Vec<Hit> {
    let dictionary = unwrap_any(extra);
    let Some(entries) = dictionary.children.get(1).filter(|_| dictionary.kind == "atom") else { return Vec::new() };
    let parts: Vec<&SyntaxNode> = entries.children.iter().filter(|c| !is_token(c, ",")).collect();
    parts
        .chunks(DICT_ENTRY_PARTS)
        .filter_map(|entry| entry.first())
        .filter(|key| {
            let word = text(key);
            let name = word.trim_matches(|c| c == '"' || c == '\'');
            unwrap_any(key).kind == "STRING" && RECORD_ATTRIBUTES.contains(&name)
        })
        .map(|key| Hit::at(key.span))
        .collect()
}

/// A key of the `extra` dictionary of a logging call that is an attribute of the log record,
/// which makes the call raise.
#[must_use]
pub fn logging_extra_attr_clash(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    log_calls(root)
        .into_iter()
        .flat_map(|l| {
            l.call
                .arguments
                .iter()
                .filter(|a| a.kind == "argument" && a.children.len() == ASSIGNMENT_PARTS && text(&a.children[0]) == "extra")
                .flat_map(|a| clashing_keys(&a.children[2]))
                .collect::<Vec<_>>()
        })
        .collect()
}
