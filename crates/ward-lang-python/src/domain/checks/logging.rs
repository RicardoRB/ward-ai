//! Logging calls whose format string and arguments disagree, and other small call checks.
use super::formats::{PercentString, split_on};
use super::helpers::{of_kinds, split_list};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;
use ward_analysis_engine::domain::regex::JavaRegex;

/// The regular expression groups of `IF_ASSIGN`: the operands, the operator and the assignment.
const LEFT_GROUP: usize = 1;
const OPERATOR_GROUP: usize = 2;
const RIGHT_GROUP: usize = 3;
const TARGET_GROUP: usize = 4;
const VALUE_GROUP: usize = 5;

// ---- strict-call ----

/// A call matching `call` that gives no `strict=`, when the target Python has the parameter.
/// `target` is `py3NN`; an invalid one is `None`.
pub fn strict_call(
    call: JavaRegex,
    minimum_minor: usize,
    minimum_arguments: usize,
    target: &str,
) -> Option<FindBoxed> {
    let target_minor: usize = target.strip_prefix("py3")?.parse().ok()?;
    Some(Box::new(move |root, _| {
        if target_minor < minimum_minor {
            return Vec::new();
        }
        of_kinds(root, &["atom_expr"])
            .into_iter()
            .filter(|visit| {
                let source = text(visit.node);
                // the pattern is anchored; the length in bytes of the match is where it ends
                let Some(head) = call.captures(&source).map(|c| c.text(0).len()) else {
                    return false;
                };
                if !source.ends_with(')') || source.contains("strict=") || head > source.len() - 1
                {
                    return false;
                }
                let arguments = split_on(&source[head..source.len() - 1], ',');
                arguments.len() >= minimum_arguments || arguments.iter().any(|a| a.starts_with('*'))
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    }))
}

// ---- module-order ----

static DOCSTRING: Pattern = Pattern::new(|| java_pattern("^[rRbBuU]?[\"']"));
const COMPOUND: [&str; 6] = ["if_stmt", "try_stmt", "with_stmt", "for_stmt", "while_stmt", "async_stmt"];
const DEFINITIONS: [&str; 4] = ["funcdef", "async_funcdef", "classdef", "decorated"];

fn has_descendant(node: &SyntaxNode, kinds: &[&str], stop: &[&str]) -> bool {
    node.children.iter().any(|c| {
        kinds.contains(&c.kind.as_str())
            || (!stop.contains(&c.kind.as_str()) && has_descendant(c, kinds, stop))
    })
}

fn is_compound(node: &SyntaxNode) -> bool {
    COMPOUND.contains(&node.kind.as_str()) || matches!(node.children.as_slice(), [only] if is_compound(only))
}

fn is_import(node: &SyntaxNode) -> bool {
    let kinds = ["import_name", "import_from"];
    kinds.contains(&node.kind.as_str()) || has_descendant(node, &kinds, &DEFINITIONS)
}

fn any_import_from_future(node: &SyntaxNode) -> bool {
    (node.kind == "import_from" && text(node).starts_with("from__future__import"))
        || node.children.iter().any(any_import_from_future)
}

/// An import after code (`import-after-code`) or a `__future__` import after a statement
/// (`future-after-statement`); `None` when the problem is unknown.
pub fn module_order(problem: &str) -> Option<FindBoxed> {
    let problem = problem.to_owned();
    ["import-after-code", "future-after-statement"]
        .contains(&problem.as_str())
        .then(|| {
            Box::new(move |root: &SyntaxNode, _: &_| {
                let (mut statement, mut code) = (false, false);
                let mut found = Vec::new();
                for child in &root.children {
                    let source = text(child);
                    if source.trim().is_empty() || (!statement && DOCSTRING.is_match(&source)) {
                        continue;
                    }
                    let imported = is_import(child);
                    let reported = if problem == "future-after-statement" {
                        any_import_from_future(child) && statement
                    } else {
                        // An import nested in an `if` or `try` is indented, so it is not an import at module level.
                        imported && code && !is_compound(child)
                    };
                    if reported {
                        found.push(Hit::at(child.span));
                    }
                    statement = true;
                    code = code || !imported;
                }
                found
            }) as FindBoxed
        })
}

// ---- min-max-builtin ----

static IF_ASSIGN: Pattern =
    Pattern::new(|| java_pattern("^if([\\w.]+)(<=?|>=?)([\\w.]+):\\s*([\\w.]+)=([\\w.]+)\\s*$"));

fn reduced_builtin(source: &str) -> Option<&'static str> {
    let found = IF_ASSIGN.whole_captures(source)?;
    let (left, mut operator, right) = (found.text(LEFT_GROUP), found.text(OPERATOR_GROUP), found.text(RIGHT_GROUP));
    let (target, value) = (found.text(TARGET_GROUP), found.text(VALUE_GROUP));
    if right == target {
        operator = match operator {
            "<" => ">",
            "<=" => ">=",
            ">" => "<",
            _ => "<=",
        };
    } else if left != target {
        return None;
    }
    if value != left && value != right {
        return None;
    }
    Some(if operator.starts_with('<') {
        "max"
    } else {
        "min"
    })
}

/// An `if a < b: a = b` that `max` (or `min`) states; `None` when `builtin` is neither.
pub fn min_max_builtin(builtin: &str) -> Option<FindBoxed> {
    let builtin = builtin.to_owned();
    ["max", "min"].contains(&builtin.as_str()).then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            of_kinds(root, &["if_stmt"])
                .into_iter()
                .filter(|v| reduced_builtin(&text(v.node)) == Some(builtin.as_str()))
                .map(|v| Hit::at(v.node.span))
                .collect()
        }) as FindBoxed
    })
}

// ---- logging-format ----

static LOG_CALL: Pattern = Pattern::new(|| {
    java_pattern(
        "^(?:\\w+\\.)*(?:logging|log|logger|_logger|LOGGER|LOG|getLogger\\([^()]*\\))\\.(?:critical|debug|error|exception|fatal|info|warn|warning)\\(",
    )
});
static KEYWORD_ARG: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*=(?!=).*"));

fn string_end(rest: &str) -> Option<usize> {
    let chars: Vec<char> = rest.chars().collect();
    let quote = *chars.first().filter(|c| **c == '"' || **c == '\'')?;
    let mut index = 1;
    while index < chars.len() {
        if chars[index] == '\\' {
            index += 2;
        } else if chars[index] == quote {
            return Some(index);
        } else {
            index += 1;
        }
    }
    None
}

#[derive(PartialEq, Eq)]
enum Outcome {
    Ok,
    Truncated,
    Unsupported,
}

/// The strict scan of a `%` format: where it fails, as the standard library does.
fn scan(format: &str) -> Outcome {
    let chars: Vec<char> = format.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '%' {
            match specifier(&chars, index + 1) {
                Ok(next) => index = next,
                Err(outcome) => return outcome,
            }
        } else {
            index += 1;
        }
    }
    Outcome::Ok
}

fn at(chars: &[char], index: usize) -> Result<char, Outcome> {
    chars.get(index).copied().ok_or(Outcome::Truncated)
}

fn next(chars: &[char], index: usize) -> Result<usize, Outcome> {
    if index + 1 >= chars.len() {
        Err(Outcome::Truncated)
    } else {
        Ok(index + 1)
    }
}

fn skip(chars: &[char], start: usize, set: &str) -> usize {
    let mut index = start;
    while index < chars.len() && set.contains(chars[index]) {
        index += 1;
    }
    index
}

fn parenthesized(chars: &[char], start: usize) -> Result<usize, Outcome> {
    if at(chars, start)? != '(' {
        return Ok(start);
    }
    let (mut depth, mut index) = (1, start + 1);
    while depth != 0 {
        index = next(chars, index)?;
        depth += match at(chars, index)? {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
    }
    next(chars, index)
}

fn specifier(chars: &[char], start: usize) -> Result<usize, Outcome> {
    let mut index = parenthesized(chars, start)?;
    index = skip(chars, index, "#0- +");
    index = skip(chars, index, "0123456789");
    if at(chars, index)? == '.' {
        index = skip(chars, next(chars, index)?, "0123456789");
    }
    if "hlL".contains(at(chars, index)?) {
        index = next(chars, index)?;
    }
    if "diouxXeEfFgGcrs%a".contains(at(chars, index)?) {
        Ok(index + 1)
    } else {
        Err(Outcome::Unsupported)
    }
}

fn positional_args(after: &str) -> usize {
    if !after.starts_with(',') || after.is_empty() {
        return 0;
    }
    split_list(&after[1..after.len() - 1])
        .iter()
        .filter(|item| !KEYWORD_ARG.is_whole_match(item))
        .count()
}

fn logging_violates(source: &str, truncated: bool) -> bool {
    let Some(head) = LOG_CALL.captures(source).map(|c| c.text(0).len()) else {
        return false;
    };
    let rest = &source[head..];
    let Some(close) = string_end(rest) else {
        return false;
    };
    let chars: Vec<char> = rest.chars().collect();
    let format: String = chars[1..close].iter().collect();
    let after: String = chars[close + 1..].iter().collect();
    let outcome = scan(&format);
    if truncated {
        outcome == Outcome::Truncated
    } else {
        outcome == Outcome::Unsupported && positional_args(&after) > 0
    }
}

/// A logging call whose format string is truncated or has an unsupported character; `None` when
/// the problem is unknown.
pub fn logging_format(problem: &str) -> Option<FindBoxed> {
    let truncated = match problem {
        "truncated" => true,
        "unsupported" => false,
        _ => return None,
    };
    Some(Box::new(move |root, _| {
        of_kinds(root, &["atom_expr"])
            .into_iter()
            .filter(|v| logging_violates(&text(v.node), truncated))
            .map(|v| Hit::at(v.node.span))
            .collect()
    }))
}

// ---- logging-args ----

static LOGGING_CALL: Pattern = Pattern::new(|| {
    java_pattern("^logging\\.(debug|info|warning|warn|error|exception|critical)\\(")
});

fn is_keyword(item: &str) -> bool {
    item.find('=').is_some_and(|eq| {
        eq > 0
            && !item[eq + 1..].starts_with('=')
            && item[..eq]
                .chars()
                .enumerate()
                .all(|(i, c)| c == '_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit()))
    })
}

fn argument_count(args: &str) -> Option<usize> {
    if args.is_empty() {
        return Some(0);
    }
    let mut count = 0;
    for item in split_on(args, ',') {
        if item.starts_with('*') {
            return None;
        }
        count += usize::from(!is_keyword(&item));
    }
    Some(count)
}

fn logging_counts(source: &str) -> Option<(PercentString, usize)> {
    let head = LOGGING_CALL.captures(source)?.text(0).len();
    let quote = source[head..]
        .chars()
        .next()
        .filter(|c| *c == '"' || *c == '\'')?;
    let close = head + 1 + source[head + 1..].find(quote)?;
    let rest = source.get(close + 1..).filter(|r| !r.is_empty())?;
    if !rest.ends_with(')') {
        return None;
    }
    let args = if rest.starts_with(',') {
        &rest[1..rest.len() - 1]
    } else {
        ""
    };
    let count = argument_count(args)?;
    Some((PercentString::parse(&source[head + 1..close]), count))
}

/// A logging call with more or fewer arguments than its `%` placeholders; `None` when the
/// problem is unknown.
pub fn logging_args(problem: &str) -> Option<FindBoxed> {
    let too_many = match problem {
        "too-many" => true,
        "too-few" => false,
        _ => return None,
    };
    Some(Box::new(move |root, _| {
        of_kinds(root, &["atom_expr"])
            .into_iter()
            .filter(|v| {
                logging_counts(&text(v.node)).is_some_and(|(format, arguments)| {
                    format.named.is_empty()
                        && if too_many {
                            arguments > format.positional
                        } else {
                            arguments < format.positional
                        }
                })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    }))
}
