//! A comment that holds a Python statement: code that was switched off instead of deleted. The
//! test is a token check over the comment text and accepts only forms that prose does not take:
//! imports, calls, assignments, block openers with their colon and `return`/`raise` of a bracketed
//! or dotted expression.
use super::file_comments::{Comment, comments};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

#[derive(PartialEq)]
enum Tok {
    Word(String),
    Number,
    Text,
    Open(bool),
    Close,
    Op(String),
}

const OPERATOR_WORDS: [&str; 8] = ["and", "or", "not", "in", "is", "if", "else", "lambda"];

const PREDICATES: [&str; 7] = ["isinstance", "issubclass", "callable", "hasattr", "len", "any", "all"];

fn is_operator_word(word: &str) -> bool {
    OPERATOR_WORDS.contains(&word)
}

/// The token that starts at `i` and the index after it.
fn scan(chars: &[char], i: usize) -> Option<(Tok, usize)> {
    let c = chars[i];
    let run = |keep: &dyn Fn(char) -> bool| i + chars[i..].iter().take_while(|x| keep(**x)).count();
    if c.is_alphabetic() || c == '_' {
        let end = run(&|x| x.is_alphanumeric() || x == '_');
        Some((Tok::Word(chars[i..end].iter().collect()), end))
    } else if c.is_ascii_digit() {
        Some((Tok::Number, run(&|x| x.is_ascii_alphanumeric() || x == '.' || x == '_')))
    } else if c == '"' || c == '\'' {
        let end = chars[i + 1..].iter().position(|x| *x == c)? + i + 1;
        Some((Tok::Text, end + 1))
    } else if "([{".contains(c) {
        Some((Tok::Open(i > 0 && chars[i - 1].is_whitespace()), i + 1))
    } else if ")]}".contains(c) {
        Some((Tok::Close, i + 1))
    } else if c == '.' {
        let spaced = i == 0 || chars[i - 1].is_whitespace() || chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        (!spaced).then(|| (Tok::Op(".".to_owned()), i + 1))
    } else {
        "+-*/%=<>!&|^~,:@".contains(c).then(|| (Tok::Op(c.to_string()), i + 1))
    }
}

/// Tokens of an expression, or `None` when the text holds a character or a spacing that code does
/// not (a dot with blanks around it, a stray quote, a trailing sentence mark).
fn tokens(text: &str) -> Option<Vec<Tok>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let (token, next) = scan(&chars, i)?;
        out.push(token);
        i = next;
    }
    Some(out)
}

/// Something a value can end with, and something a value can start with.
fn ends_value(token: &Tok) -> bool {
    matches!(token, Tok::Number | Tok::Text | Tok::Close) || matches!(token, Tok::Word(w) if !is_operator_word(w))
}

fn starts_value(token: &Tok) -> bool {
    matches!(token, Tok::Number | Tok::Text | Tok::Open(_)) || matches!(token, Tok::Word(w) if !is_operator_word(w))
}

/// Brackets balance and no two values stand side by side, which is how prose reads; a bracket
/// that follows a value must touch it (a call or a subscript).
fn expression(tokens: &[Tok]) -> bool {
    let mut depth = 0_i32;
    for pair in tokens.windows(2) {
        let touching = matches!(pair[1], Tok::Open(false));
        if ends_value(&pair[0]) && starts_value(&pair[1]) && !touching {
            return false;
        }
    }
    for token in tokens {
        match token {
            Tok::Open(_) => depth += 1,
            Tok::Close => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    let starts_with_operator = matches!(tokens.first(), Some(Tok::Word(w)) if is_operator_word(w) && w != "not" && w != "lambda");
    depth == 0 && !tokens.is_empty() && !starts_with_operator && !matches!(tokens.last(), Some(Tok::Op(_)))
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_') && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn dotted(text: &str) -> bool {
    !text.is_empty() && text.split('.').all(is_name)
}

fn import_statement(body: &str) -> bool {
    if let Some(rest) = body.strip_prefix("import ") {
        return rest.split(',').all(|part| {
            let mut words = part.split_whitespace();
            let name = words.next().unwrap_or_default();
            let alias = (words.next(), words.next(), words.next());
            dotted(name) && matches!(alias, (None, _, _) | (Some("as"), Some(_), None))
        });
    }
    let Some(rest) = body.strip_prefix("from ") else { return false };
    let Some((module, names)) = rest.split_once(" import ") else { return false };
    let names = names.trim().trim_start_matches('(').trim_end_matches(')');
    let module_ok = dotted(module.trim_start_matches('.')) || module.chars().all(|c| c == '.');
    let names_ok = names.split(',').all(|part| {
        let words: Vec<&str> = part.split_whitespace().collect();
        matches!(words.as_slice(), ["*"] | [_] | [_, "as", _]) && words.iter().all(|w| *w == "*" || *w == "as" || is_name(w))
    });
    module_ok && names_ok
}

fn has_structure(tokens: &[Tok]) -> bool {
    tokens.iter().any(|t| matches!(t, Tok::Open(_) | Tok::Op(_) | Tok::Text | Tok::Number))
}

/// One call chain such as `print(x)` or `app.run(debug=True)`, with nothing around it.
fn call(tokens: &[Tok]) -> bool {
    // a bare predicate call has no effect as a statement, so a comment that holds one states a condition
    let named = matches!(tokens.first(), Some(Tok::Word(w)) if !is_operator_word(w) && !PREDICATES.contains(&w.as_str()));
    let chained = matches!(tokens.get(1), Some(Tok::Op(dot)) if dot == ".") || matches!(tokens.get(1), Some(Tok::Open(false)));
    let mut depth = 0_i32;
    let mut at_top_level_value = true;
    for token in tokens {
        match token {
            Tok::Open(_) => depth += 1,
            Tok::Close => depth -= 1,
            Tok::Word(_) | Tok::Text | Tok::Number if depth == 0 => at_top_level_value &= matches!(token, Tok::Word(_)),
            _ => {}
        }
    }
    named && chained && at_top_level_value && matches!(tokens.last(), Some(Tok::Close)) && tokens.iter().any(|t| matches!(t, Tok::Open(false))) && expression(tokens)
}

fn assignment(body: &str) -> bool {
    let Some((target, value)) = body.split_once('=') else { return false };
    let target = target.trim_end_matches(['+', '-', '*', '/', '%', '|', '&', '^']).trim_end();
    let value = value.trim();
    if value.starts_with('=') || value.is_empty() || target.contains(['<', '>', '!', ':', ' ']) && !target.contains('[') {
        return false;
    }
    let base_ok = target.trim().split(['.', '[']).next().is_some_and(is_name);
    base_ok && tokens(target.trim()).is_some_and(|t| expression(&t)) && tokens(value).is_some_and(|t| expression(&t) && !t.is_empty())
}

fn opener(body: &str) -> bool {
    if matches!(body, "else:" | "try:" | "finally:") {
        return true;
    }
    let Some(head) = body.strip_suffix(':') else { return false };
    let Some((keyword, rest)) = head.split_once(' ') else { return false };
    let expr = |text: &str| tokens(text).is_some_and(|t| expression(&t));
    match keyword {
        "def" => rest.contains('(') && is_name(rest.split('(').next().unwrap_or_default()) && expr(rest),
        "class" => is_name(rest.split('(').next().unwrap_or_default().trim()) && expr(rest),
        "for" => rest.split_once(" in ").is_some_and(|(var, seq)| is_name(var.trim()) && expr(seq)),
        "if" | "elif" | "while" | "with" | "except" => tokens(rest).is_some_and(|t| expression(&t) && has_structure(&t)),
        _ => false,
    }
}

fn keyword_statement(body: &str) -> bool {
    let Some((keyword, rest)) = body.split_once(' ') else { return false };
    matches!(keyword, "return" | "raise" | "assert" | "del" | "yield" | "await")
        && tokens(rest).is_some_and(|t| expression(&t) && t.iter().any(|x| matches!(x, Tok::Open(_) | Tok::Op(_))))
}

fn statement(body: &str) -> bool {
    import_statement(body) || opener(body) || keyword_statement(body) || assignment(body) || tokens(body).is_some_and(|t| call(&t))
}

/// Code starts the comment at once or after one blank; a deeper indent is an example in prose.
fn candidate(comment: &Comment) -> bool {
    let after = comment.text.trim_start_matches('#');
    comment.own_line && !comment.text.starts_with("#!") && !after.starts_with("  ") && !comment.body().is_empty()
}

/// The comment block above `index` (adjacent own-line comments) holds a doctest prompt, or its
/// last line ends in a colon and is no statement: the lines below it are an example in prose.
fn follows_prose_example(all: &[Comment], index: usize) -> bool {
    let mut line = all[index].line;
    let mut previous = all[..index].iter().rev().take_while(|c| {
        let adjacent = c.own_line && c.line + 1 == line;
        line = c.line;
        adjacent
    });
    let first = previous.next();
    first.is_some_and(|c| c.body().ends_with(':') && !statement(c.body())) || first.into_iter().chain(previous).any(|c| c.body().starts_with(">>>"))
}

/// A comment line that holds a statement and is no example inside a block of prose.
#[must_use]
pub fn commented_out_code(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    let all = comments(root, unit);
    (0..all.len())
        .filter(|&index| {
            let comment = &all[index];
            candidate(comment) && !comment.body().starts_with(':') && statement(comment.body()) && !follows_prose_example(&all, index)
        })
        .map(|index| all[index].hit())
        .collect()
}
