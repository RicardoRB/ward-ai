//! Returns, loops that build a collection by hand, logging calls inside and outside handlers,
//! f-string conversions, private imports and lambdas that an operator function replaces.
use super::bodies::own_scope;
use super::docstring::docstring;
use super::helpers::{bare_name, decorator_names, of_kinds, unwrap_any};
use super::shapes::statements;
use super::support::Hit;
use crate::domain::fstring;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

// ---- shared readers ----

fn is_token(node: &SyntaxNode, word: &str) -> bool {
    node.children.is_empty() && text(node) == word
}

/// The statement lists of the file and of every block.
fn statement_lists(root: &SyntaxNode) -> Vec<Vec<&SyntaxNode>> {
    let mut lists = vec![statements(root)];
    lists.extend(of_kinds(root, &["block"]).into_iter().map(|visit| statements(visit.node)));
    lists
}

/// The statement a `stmt` node holds, looked through its wrappers and its line of simple statements.
fn core(statement: &SyntaxNode) -> &SyntaxNode {
    let node = unwrap_any(statement);
    match node.children.first() {
        Some(first) if node.kind == "simple_stmts" => unwrap_any(first),
        _ => node,
    }
}

fn sole_statement(block: &SyntaxNode) -> Option<&SyntaxNode> {
    let all = statements(block);
    (all.len() == 1).then(|| all[0])
}

/// The arguments of a call trailer `( ... )`, the commas dropped.
fn call_arguments(trailer: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    if trailer.kind != "trailer" || !trailer.children.first().is_some_and(|open| is_token(open, "(")) {
        return None;
    }
    Some(match trailer.children.as_slice() {
        [_, inner, _] if inner.kind == "arglist" => inner.children.iter().filter(|c| !is_token(c, ",")).collect(),
        [_, inner, _] => vec![inner],
        _ => Vec::new(),
    })
}

/// A call `receiver.method(arguments)` read from an `atom_expr`.
struct MethodCall<'t> {
    receiver: Vec<&'t SyntaxNode>,
    method: String,
    arguments: Vec<&'t SyntaxNode>,
}

fn method_call(node: &SyntaxNode) -> Option<MethodCall<'_>> {
    if node.kind != "atom_expr" || node.children.len() < 3 {
        return None;
    }
    let (receiver, tail) = node.children.split_at(node.children.len() - 2);
    let [dot, call] = tail else { return None };
    let [point, name] = dot.children.as_slice() else { return None };
    if dot.kind != "trailer" || !is_token(point, ".") {
        return None;
    }
    Some(MethodCall { receiver: receiver.iter().collect(), method: text(name), arguments: call_arguments(call)? })
}

fn receiver_text(call: &MethodCall<'_>) -> String {
    call.receiver.iter().map(|part| text(part)).collect()
}

fn is_generator(function: &SyntaxNode) -> bool {
    !own_scope(function, &["yield_expr", "yield_stmt"]).is_empty()
}

fn returned(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    statement.children.get(1)
}

fn is_none(value: &SyntaxNode) -> bool {
    text(value) == "None"
}

// ---- returns ----

/// An explicit `return None` in a function that returns nothing else.
#[must_use]
pub fn unnecessary_return_none(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|function| !is_generator(function.node))
        .flat_map(|function| {
            let returns = own_scope(function.node, &["return_stmt"]);
            let valued = returns.iter().any(|r| returned(r).is_some_and(|value| !is_none(value)));
            let explicit: Vec<Hit> =
                returns.iter().filter(|r| returned(r).is_some_and(is_none)).map(|r| Hit::at(r.span)).collect();
            if valued { Vec::new() } else { explicit }
        })
        .collect()
}

/// A bare `return` in a function that returns a value elsewhere.
#[must_use]
pub fn implicit_return_value(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|function| !is_generator(function.node))
        .flat_map(|function| {
            let returns = own_scope(function.node, &["return_stmt"]);
            let valued = returns.iter().any(|r| returned(r).is_some_and(|value| !is_none(value)));
            let bare: Vec<Hit> = returns.iter().filter(|r| returned(r).is_none()).map(|r| Hit::at(r.span)).collect();
            if valued { bare } else { Vec::new() }
        })
        .collect()
}

fn bool_return(statement: &SyntaxNode) -> Option<bool> {
    let node = core(statement);
    if node.kind != "return_stmt" {
        return None;
    }
    match text(returned(node)?).as_str() {
        "True" => Some(true),
        "False" => Some(false),
        _ => None,
    }
}

/// The boolean that `for x in y: if c: return B` returns inside the loop.
fn loop_returns(node: &SyntaxNode) -> Option<bool> {
    if node.kind != "for_stmt" || node.children.len() != 6 {
        return None;
    }
    let branch = core(sole_statement(&node.children[5])?);
    if branch.kind != "if_stmt" || branch.children.len() != 4 {
        return None;
    }
    bool_return(sole_statement(&branch.children[3])?)
}

/// A loop that returns one boolean when a condition holds, followed by the other boolean, which
/// `any` or `all` states.
#[must_use]
pub fn reimplemented_builtin(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    statement_lists(root)
        .into_iter()
        .flat_map(|list| {
            list.windows(2)
                .filter_map(|pair| {
                    let node = core(pair[0]);
                    let inside = loop_returns(node)?;
                    (bool_return(pair[1]) == Some(!inside)).then(|| Hit::with(node.span, if inside { "any" } else { "all" }))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

// ---- loops that build a collection ----

/// A `for` loop whose body is one statement, or one `if` without `else` around one statement.
struct SimpleLoop<'t> {
    node: &'t SyntaxNode,
    names: Vec<String>,
    statement: &'t SyntaxNode,
    conditional: bool,
}

fn simple_loops(root: &SyntaxNode) -> Vec<SimpleLoop<'_>> {
    of_kinds(root, &["for_stmt"])
        .into_iter()
        .filter_map(|visit| {
            let node = visit.node;
            if node.children.len() != 6 {
                return None;
            }
            let mut statement = core(sole_statement(&node.children[5])?);
            let mut conditional = false;
            if statement.kind == "if_stmt" && statement.children.len() == 4 {
                statement = core(sole_statement(&statement.children[3])?);
                conditional = true;
            }
            let names = leaves(&node.children[1]).into_iter().filter(|l| l.kind == "NAME").map(text).collect();
            Some(SimpleLoop { node, names, statement, conditional })
        })
        .collect()
}

/// The loops whose one statement is `receiver.method(<the loop variable>)` for one of `methods`.
fn loops_calling<'t>(root: &'t SyntaxNode, methods: &[&str], conditional: bool) -> Vec<(&'t SyntaxNode, String)> {
    simple_loops(root)
        .into_iter()
        .filter(|l| l.conditional == conditional && l.names.len() == 1)
        .filter_map(|l| {
            let call = method_call(l.statement)?;
            let [argument] = call.arguments.as_slice() else { return None };
            let own = text(argument) == l.names[0] && receiver_text(&call) != l.names[0];
            (methods.contains(&call.method.as_str()) && own).then_some((l.node, call.method))
        })
        .collect()
}

/// A loop that adds each item to a set one by one.
#[must_use]
pub fn for_loop_set_mutations(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["add", "discard"], false)
        .into_iter()
        .map(|(node, method)| Hit::with(node.span, if method == "add" { "update" } else { "difference_update" }))
        .collect()
}

/// A loop that writes each item to a file one by one.
#[must_use]
pub fn for_loop_writes(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["write"], false).into_iter().map(|(node, _)| Hit::at(node.span)).collect()
}

/// A loop that appends each item of an iterable to a list unchanged.
#[must_use]
pub fn manual_list_copy(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    loops_calling(root, &["append"], false).into_iter().map(|(node, _)| Hit::at(node.span)).collect()
}

/// A loop that appends a changed or filtered item to a list.
#[must_use]
pub fn manual_list_comprehension(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    simple_loops(root)
        .into_iter()
        .filter_map(|l| {
            let call = method_call(l.statement)?;
            // `groups[key].append(item)` fills one list of many; a comprehension cannot write it.
            let into_item = call.receiver.iter().any(|part| text(part).starts_with('['));
            let [argument] = call.arguments.as_slice() else { return None };
            let keyword = argument.kind == "argument" && argument.children.len() == 3;
            let own = text(argument) == l.names.join(",");
            let wanted = if l.conditional { l.names.len() == 1 && own && receiver_text(&call) != l.names[0] } else { !keyword && !own };
            (call.method == "append" && !into_item && wanted).then_some(l.node.span)
        })
        .map(Hit::at)
        .collect()
}

/// A loop that stores each item under a key in a dictionary.
#[must_use]
pub fn manual_dict_comprehension(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    simple_loops(root)
        .into_iter()
        .filter(|l| l.statement.kind == "expr_stmt" && l.statement.children.len() == 3 && is_token(&l.statement.children[1], "="))
        .filter(|l| {
            let target = unwrap_any(&l.statement.children[0]);
            let [receiver, index] = target.children.as_slice() else { return false };
            let keyed = leaves(index).into_iter().any(|leaf| leaf.kind == "NAME" && l.names.contains(&text(leaf)));
            // A loop over the dictionary it writes updates it in place; a comprehension would build another one.
            let walked = |name: &String| leaves(&l.node.children[3]).first().is_some_and(|leaf| text(leaf) == *name);
            target.kind == "atom_expr"
                && index.kind == "trailer"
                && is_token(&index.children[0], "[")
                && bare_name(receiver).is_some_and(|name| !l.names.contains(&name) && !walked(&name))
                && keyed
        })
        .map(|l| Hit::at(l.node.span))
        .collect()
}

/// `name = {}` followed at once by a store of a key into the same dictionary.
#[must_use]
pub fn dict_init_mutate(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    statement_lists(root)
        .into_iter()
        .flat_map(|list| {
            list.windows(2)
                .filter_map(|pair| {
                    let (first, second) = (core(pair[0]), core(pair[1]));
                    let [target, equals, value] = first.children.as_slice() else { return None };
                    let name = bare_name(target)?;
                    let assigned = first.kind == "expr_stmt" && is_token(equals, "=") && text(value) == "{}";
                    let [store, store_equals, _] = second.children.as_slice() else { return None };
                    let keyed = unwrap_any(store);
                    let [receiver, index] = keyed.children.as_slice() else { return None };
                    let stores = second.kind == "expr_stmt"
                        && is_token(store_equals, "=")
                        && keyed.kind == "atom_expr"
                        && is_token(&index.children[0], "[")
                        && bare_name(receiver).as_deref() == Some(name.as_str());
                    (assigned && stores).then(|| Hit::at(first.span))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

// ---- logging ----

const LEVELS: [&str; 9] = ["debug", "info", "warning", "warn", "error", "critical", "fatal", "exception", "log"];
const LOGGERS: [&str; 7] = ["logging", "log", "logger", "_logger", "LOGGER", "LOG", "_log"];
const RECORD_ATTRIBUTES: [&str; 23] = [
    "name", "msg", "args", "levelname", "levelno", "pathname", "filename", "module", "exc_info", "exc_text", "stack_info",
    "lineno", "funcName", "created", "msecs", "relativeCreated", "thread", "threadName", "processName", "process",
    "taskName", "message", "asctime",
];

/// Whether the file imports the module `module`, as `import module` or `from module import`.
fn imports(root: &SyntaxNode, module: &str) -> bool {
    of_kinds(root, &["import_name", "import_from"]).into_iter().any(|visit| {
        let tokens: Vec<String> = leaves(visit.node).into_iter().map(text).collect();
        if visit.node.kind == "import_from" {
            return tokens.get(1).is_some_and(|name| name == module);
        }
        tokens.iter().enumerate().any(|(at, word)| word == module && tokens.get(at + 1).is_none_or(|next| next != "."))
    })
}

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
            let [_, _, as_word, name] = clause.children.as_slice().get(..4)? else { return None };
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
        .chunks(3)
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
                .filter(|a| a.kind == "argument" && a.children.len() == 3 && text(&a.children[0]) == "extra")
                .flat_map(|a| clashing_keys(&a.children[2]))
                .collect::<Vec<_>>()
        })
        .collect()
}

// ---- f-strings ----

/// The expression of each replacement field of an f-string token, with whether the field has a
/// conversion.
fn fields(token: &[char]) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < token.len() {
        if token[index] == '{' && token.get(index + 1) == Some(&'{') {
            index += 2;
        } else if token[index] == '{' {
            let (field, next) = one_field(token, index + 1);
            found.push(field);
            index = next;
        } else {
            index += 1;
        }
    }
    found
}

fn one_field(token: &[char], start: usize) -> ((String, bool), usize) {
    let (mut depth, mut index, mut expression_end, mut converted) = (1_i32, start, None, false);
    while index < token.len() && depth > 0 {
        let current = token[index];
        if fstring::is_quote(&current) {
            index = fstring::skip_string(token, index);
            continue;
        }
        match current {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            '!' | ':' if depth == 1 && expression_end.is_none() && token.get(index + 1) != Some(&'=') => {
                expression_end = Some(index);
                converted = current == '!';
            }
            _ => {}
        }
        index += 1;
    }
    let end = expression_end.unwrap_or_else(|| index.saturating_sub(1)).max(start);
    ((token[start..end.min(token.len())].iter().collect(), converted), index)
}

/// Whether `expression` is one call of `str`, `repr` or `ascii` with one argument.
fn is_conversion_call(expression: &str) -> bool {
    let trimmed = expression.trim();
    let Some(open) = trimmed.find('(') else { return false };
    let balanced = trimmed.ends_with(')') && {
        let mut depth = 0_i32;
        let mut closes_last = true;
        for (at, c) in trimmed.char_indices().skip(open) {
            depth += i32::from(c == '(') - i32::from(c == ')');
            if depth == 0 && at + 1 < trimmed.len() {
                closes_last = false;
            }
        }
        closes_last
    };
    balanced && ["str", "repr", "ascii"].contains(&&trimmed[..open]) && !trimmed[open + 1..trimmed.len() - 1].contains(',')
}

/// An f-string field that calls `str`, `repr` or `ascii` where a conversion flag does the same.
#[must_use]
pub fn explicit_f_string_type_conversion(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    leaves(root)
        .into_iter()
        .filter(|leaf| leaf.kind == "STRING")
        .filter(|leaf| {
            let token = text(leaf);
            fstring::is_f_string(&token)
                && fields(&token.chars().collect::<Vec<_>>()).iter().any(|(expression, converted)| !converted && is_conversion_call(expression))
        })
        .map(|leaf| Hit::at(leaf.span))
        .collect()
}

// ---- imports and string literals ----

fn is_private(name: &str) -> bool {
    name.starts_with('_') && name != "_" && !(name.starts_with("__") && name.ends_with("__"))
}

/// The words of an import that name a module or an imported name, aliases left out.
fn imported_words(import: &SyntaxNode) -> Vec<String> {
    let tokens: Vec<String> = leaves(import).into_iter().map(text).collect();
    let mut words = Vec::new();
    let mut after_as = false;
    for token in tokens.iter().skip(1) {
        match token.as_str() {
            "as" => after_as = true,
            "," | "(" | ")" => after_as = false,
            "import" | "." | "..." => {}
            word if !after_as => words.push(word.to_owned()),
            _ => {}
        }
    }
    words
}

/// An absolute import of a module or name that starts with an underscore.
#[must_use]
pub fn import_private_name(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["import_name", "import_from"])
        .into_iter()
        .filter(|visit| {
            let relative = visit.node.kind == "import_from" && leaves(visit.node).get(1).is_some_and(|t| text(t).starts_with('.'));
            // `_typeshed` is the stub-only module that typeshed documents for typing-only imports.
            let words = imported_words(visit.node);
            let typeshed = words.first().is_some_and(|word| word == "_typeshed");
            !relative && !typeshed && words.iter().any(|word| is_private(word))
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

/// Strings joined without an operator over a backslash line continuation.
#[must_use]
pub fn multi_line_implicit_string_concatenation(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom"])
        .into_iter()
        .filter(|visit| {
            visit.node.children.windows(2).any(|pair| {
                let strings = pair.iter().all(|c| c.kind == "STRING");
                // Spans count code points; the text is sliced in bytes.
                let (first, second) = (pair[0].span.byte_range(unit.text()), pair[1].span.byte_range(unit.text()));
                let between = first.zip(second).and_then(|(first, second)| unit.text().get(first.end..second.start));
                strings && between.is_some_and(|gap| gap.contains('\\'))
            })
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

// ---- lambdas and annotations ----

const OPERATORS: [&str; 20] =
    ["+", "-", "*", "/", "//", "%", "**", "@", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "in"];

/// A lambda of two parameters that applies one binary operator to them in order.
#[must_use]
pub fn reimplemented_operator(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["lambdef"])
        .into_iter()
        .filter(|visit| {
            let [_, parameters, colon, body] = visit.node.children.as_slice() else { return false };
            let names: Vec<String> = leaves(parameters).into_iter().filter(|l| l.kind == "NAME").map(text).collect();
            let plain = parameters.kind == "varargslist" && text(parameters).matches(['=', '*']).count() == 0;
            let operation = unwrap_any(body);
            let [left, operator, right] = operation.children.as_slice() else { return false };
            let operand = |node: &SyntaxNode, name: &String| bare_name(node).as_ref() == Some(name);
            is_token(colon, ":")
                && plain
                && names.len() == 2
                && OPERATORS.contains(&text(operator).as_str())
                && text(operator) != "in"
                && operand(left, &names[0])
                && operand(right, &names[1])
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

const SELF_RETURNING: [&str; 17] = [
    "__new__", "__enter__", "__aenter__", "__iadd__", "__isub__", "__imul__", "__itruediv__", "__ifloordiv__", "__imod__",
    "__ipow__", "__ilshift__", "__irshift__", "__iand__", "__ixor__", "__ior__", "__imatmul__", "__aiter__",
];

/// A method that returns its own instance, annotated with the name of its class instead of `Self`.
#[must_use]
pub fn non_self_return_type(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|visit| {
            let function = visit.node;
            let name = text(function.children.get(1)?);
            let class = visit.ancestors.iter().rev().find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef"))?;
            let header: Vec<String> = class.children.iter().take_while(|c| !is_token(c, ":")).flat_map(|c| leaves(c)).map(text).collect();
            let metaclass = header.iter().skip(2).any(|word| word == "type");
            let arrow = function.children.iter().position(|c| is_token(c, "->"))?;
            let annotation = function.children.get(arrow + 1)?;
            let written = text(annotation);
            let class_name = header.get(1)?;
            let names_class = written.trim_matches(|c| c == '"' || c == '\'') == *class_name;
            (class.kind == "classdef" && SELF_RETURNING.contains(&name.as_str()) && !metaclass && names_class)
                .then(|| Hit::at(annotation.span))
        })
        .collect()
}

// ---- pytest fixtures and tests ----

/// The `decorated` nodes of a file that imports `pytest`, with their function.
fn pytest_functions(root: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    if !imports(root, "pytest") {
        return Vec::new();
    }
    of_kinds(root, &["decorated"])
        .into_iter()
        .filter_map(|visit| Some((visit.node, *own_scope(visit.node, &["funcdef"]).first()?)))
        .collect()
}

fn is_fixture(decorated: &SyntaxNode) -> bool {
    decorator_names(decorated).iter().any(|name| name == "pytest.fixture")
}

/// The decorators of `decorated` that are `pytest.mark.<mark>`, called or not.
fn marks<'t>(decorated: &'t SyntaxNode, mark: &str) -> Vec<&'t SyntaxNode> {
    own_scope(decorated, &["decorator"])
        .into_iter()
        .filter(|decorator| {
            let source = text(decorator);
            let name = source.strip_prefix('@').unwrap_or(&source);
            name.split('(').next().map(str::trim) == Some(format!("pytest.mark.{mark}").as_str())
        })
        .collect()
}

fn fixtures_marked(root: &SyntaxNode, mark: &str) -> Vec<Hit> {
    pytest_functions(root)
        .into_iter()
        .filter(|(decorated, _)| is_fixture(decorated))
        .flat_map(|(decorated, _)| marks(decorated, mark).into_iter().map(|d| Hit::at(d.span)).collect::<Vec<_>>())
        .collect()
}

/// A fixture marked with `usefixtures`, which a fixture cannot use.
#[must_use]
pub fn pytest_erroneous_use_fixtures_on_fixture(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    fixtures_marked(root, "usefixtures")
}

/// A fixture marked with `asyncio`, which only tests need.
#[must_use]
pub fn pytest_unnecessary_asyncio_mark_on_fixture(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    fixtures_marked(root, "asyncio")
}

/// A fixture whose only `yield` is its last statement, so nothing runs after it.
#[must_use]
pub fn pytest_useless_yield_fixture(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    pytest_functions(root)
        .into_iter()
        .filter(|(decorated, _)| is_fixture(decorated))
        .filter_map(|(_, function)| {
            let yields = own_scope(function, &["yield_expr"]);
            let [only] = yields.as_slice() else { return None };
            let block = function.children.iter().find(|c| c.kind == "block")?;
            let last = *statements(block).last()?;
            // A yield nested in `with`, `try` or a loop has its teardown there, and `yield from` runs the teardown of the generator it delegates to.
            let bare = last.span.start_offset() == only.span.start_offset() && !leaves(only).get(1).is_some_and(|word| text(word) == "from");
            (bare && within_span(last.span, only.span)).then(|| Hit::at(only.span))
        })
        .collect()
}

fn within_span(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

/// A test function with a parameter that has a default value, which pytest ignores.
#[must_use]
pub fn pytest_parameter_with_default_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    if !imports(root, "pytest") {
        return Vec::new();
    }
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|visit| {
            let tested = visit.node.children.get(1).is_some_and(|name| text(name).starts_with("test"));
            let defaults = visit.node.children.iter().find(|c| c.kind == "parameters").is_some_and(|parameters| {
                of_kinds(parameters, &["typedargslist"]).into_iter().any(|list| list.node.children.iter().any(|c| is_token(c, "=")))
            });
            tested && defaults
        })
        .map(|visit| Hit::at(visit.node.span))
        .collect()
}

// ---- blank lines around docstrings ----

fn line_text<'a>(lines: &[&'a str], number: usize) -> &'a str {
    number.checked_sub(1).and_then(|at| lines.get(at)).copied().unwrap_or_default()
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The lines of the file, and the functions or classes with their docstring.
fn documented<'t>(root: &'t SyntaxNode, kind: &str) -> Vec<(&'t SyntaxNode, &'t SyntaxNode)> {
    of_kinds(root, &[kind]).into_iter().filter_map(|visit| Some((visit.node, docstring(visit.node)?))).collect()
}

/// The count of blank lines between the `:` that ends a header and the docstring below it, when
/// every line between them is blank.
fn blank_lines_before(scope: &SyntaxNode, string: &SyntaxNode, lines: &[&str]) -> usize {
    let Some(colon) = scope.children.iter().find(|c| is_token(c, ":")) else { return 0 };
    let (from, to) = (colon.span.end_line() + 1, string.span.start_line());
    if from >= to || !(from..to).all(|number| line_text(lines, number).trim().is_empty()) {
        return 0;
    }
    to - from
}

fn before_docstrings(root: &SyntaxNode, unit: &SourceUnit, kind: &str) -> Vec<Hit> {
    let lines: Vec<&str> = unit.text().split('\n').collect();
    documented(root, kind)
        .into_iter()
        .filter(|(scope, string)| blank_lines_before(scope, string, &lines) > 0)
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}

/// The blank lines after a docstring and the first line that follows them, when that line is
/// still in the body of the scope.
fn blank_lines_after<'a>(string: &SyntaxNode, lines: &[&'a str]) -> Option<(usize, &'a str)> {
    let body = indentation(line_text(lines, string.span.start_line()));
    // The span of a multi-line string token ends on its first line, so the last line is counted from the text.
    let mut number = string.span.start_line() + text(string).matches('\n').count() + 1;
    let mut blank = 0;
    while number <= lines.len() && line_text(lines, number).trim().is_empty() {
        blank += 1;
        number += 1;
    }
    let next = line_text(lines, number);
    (number <= lines.len() && indentation(next) >= body).then_some((blank, next))
}

fn opens_scope(line: &str) -> bool {
    let word = line.trim_start();
    ["def ", "class ", "async def ", "@"].iter().any(|opener| word.starts_with(opener))
}

/// A blank line between a function header and its docstring.
#[must_use]
pub fn blank_line_before_function(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    before_docstrings(root, unit, "funcdef")
}

/// A blank line between a class header and its docstring.
#[must_use]
pub fn blank_line_before_class(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    before_docstrings(root, unit, "classdef")
}

/// A class docstring that follows its header without a blank line.
#[must_use]
pub fn incorrect_blank_line_before_class(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    documented(root, "classdef")
        .into_iter()
        .filter(|(scope, string)| scope.children.iter().find(|c| is_token(c, ":")).is_some_and(|colon| colon.span.end_line() + 1 == string.span.start_line()))
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}

/// A blank line after a function docstring, before code that is not a nested definition.
#[must_use]
pub fn blank_line_after_function(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let lines: Vec<&str> = unit.text().split('\n').collect();
    documented(root, "funcdef")
        .into_iter()
        .filter(|(_, string)| blank_lines_after(string, &lines).is_some_and(|(blank, next)| blank > 0 && !opens_scope(next)))
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}

/// A class docstring that is followed by code without a blank line.
#[must_use]
pub fn incorrect_blank_line_after_class(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let lines: Vec<&str> = unit.text().split('\n').collect();
    documented(root, "classdef")
        .into_iter()
        .filter(|(_, string)| blank_lines_after(string, &lines).is_some_and(|(blank, _)| blank == 0))
        .map(|(_, string)| Hit::at(string.span))
        .collect()
}
