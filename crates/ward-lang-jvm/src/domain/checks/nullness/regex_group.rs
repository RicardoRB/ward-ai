//! Whether `matcher.group(n)` can be null. `Matcher.group` returns null only for a group that did
//! not take part in the match, and throws when nothing matched, so a group that every match must
//! pass through is never null. The pattern is read when it is a string literal passed to
//! `Pattern.compile`, either inline or in a field, and the matcher is a local of the method.
use super::flow::Call;
use super::model::{Method, Type};
use super::syntax::{expressions, operator, scan};
use ward_analysis_engine::domain::check::{text, visits};

/// Whether `found` is `m.group(x)` on a local matcher of a constant pattern whose group `x` is
/// required.
pub(super) fn required(found: &Call<'_>, ty: &Type<'_>, method: &Method<'_>) -> bool {
    if found.name != "group" || found.args.len() != 1 {
        return false;
    }
    let Some(regex) = pattern_of(&found.receiver, ty, method) else {
        return false;
    };
    let argument = text(found.args[0]);
    let group = match argument.parse::<usize>() {
        Ok(index) => Group::Index(index),
        Err(_) => match literal(&argument) {
            Some(name) => Group::Name(name),
            None => return false,
        },
    };
    groups_required(&regex, &group)
}

enum Group {
    Index(usize),
    Name(String),
}

/// The regular expression of the pattern the local `matcher` was made from.
fn pattern_of(matcher: &str, ty: &Type<'_>, method: &Method<'_>) -> Option<String> {
    let declaration = scan(method.body, &["localVariableDeclaration"])
        .into_iter()
        .find(|declaration| {
            visits(declaration, &|kind| kind == "variableDeclaratorId")
                .iter()
                .any(|visit| text(visit.node) == matcher)
        })?;
    let written = text(declaration);
    let init = match written.split_once('=') {
        Some((_, init)) => init.to_owned(),
        None => assigned(matcher, method)?,
    };
    let (source, _) = init.trim().split_once(".matcher(")?;
    let source = source.trim();
    if let Some(inline) = source.strip_prefix("Pattern.compile(") {
        return compiled(inline);
    }
    let field = ty.fields.iter().find(|field| field.name == source)?;
    let field_text = text(field.node);
    let (_, init) = field_text.split_once('=')?;
    compiled(init.trim().strip_prefix("Pattern.compile(")?)
}

/// The value the one assignment `matcher = value` of the method gives a matcher declared without one.
fn assigned(matcher: &str, method: &Method<'_>) -> Option<String> {
    let mut values = expressions(method.body)
        .into_iter()
        .filter(|expression| operator(expression) == "=" && text(&expression.children[0]) == matcher);
    let value = values.next()?;
    values.next().is_none().then(|| text(&value.children[2]))
}

/// The literal that starts `rest` when it is the first argument of the call.
fn compiled(rest: &str) -> Option<String> {
    let rest = rest.trim_start();
    let (value, tail) = string_literal(rest)?;
    matches!(tail.trim_start().chars().next(), Some(')' | ',')).then_some(value)
}

fn literal(argument: &str) -> Option<String> {
    let (value, tail) = string_literal(argument.trim())?;
    tail.is_empty().then_some(value)
}

/// The value of the string literal at the start of `text`, and what follows it.
fn string_literal(text: &str) -> Option<(String, &str)> {
    let mut chars = text.strip_prefix('"')?.char_indices();
    let mut value = String::new();
    let rest = text.strip_prefix('"')?;
    while let Some((index, c)) = chars.next() {
        match c {
            '"' => return Some((value, &rest[index + 1..])),
            '\\' => value.push(match chars.next()?.1 {
                'n' => '\n',
                't' => '\t',
                other => other,
            }),
            other => value.push(other),
        }
    }
    None
}

struct Frame {
    parent: usize,
    alternation: bool,
    zero: bool,
}

/// Whether the capturing group `wanted` of `regex` takes part in every match.
fn groups_required(regex: &str, wanted: &Group) -> bool {
    if matches!(wanted, Group::Index(0)) {
        return true;
    }
    let Some((frames, captures)) = parse(regex) else {
        return false;
    };
    let found = match wanted {
        Group::Index(index) => captures.get(index - 1),
        Group::Name(name) => captures
            .iter()
            .find(|(named, _)| named.as_deref() == Some(name.as_str())),
    };
    found.is_some_and(|(_, frame)| every_match_passes(&frames, *frame))
}

fn every_match_passes(frames: &[Frame], frame: usize) -> bool {
    if frames[frame].zero {
        return false;
    }
    let mut at = frames[frame].parent;
    loop {
        let level = &frames[at];
        if level.alternation || (at != 0 && level.zero) {
            return false;
        }
        if at == 0 {
            return true;
        }
        at = level.parent;
    }
}

type Captures = Vec<(Option<String>, usize)>;

/// The groups of `regex`, or none when it uses a construct this reader does not know.
fn parse(regex: &str) -> Option<(Vec<Frame>, Captures)> {
    let chars: Vec<char> = regex.chars().collect();
    let mut frames = vec![Frame {
        parent: 0,
        alternation: false,
        zero: false,
    }];
    let mut captures = Captures::new();
    let mut open = vec![0_usize];
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '\\' => at = skip_escape(&chars, at),
            '[' => at = skip_class(&chars, at)?,
            '|' => {
                frames[*open.last()?].alternation = true;
                at += 1;
            }
            '(' => at = open_group(&chars, at, &mut frames, &mut captures, &mut open)?,
            ')' => {
                let closed = open.pop().filter(|_| !open.is_empty())?;
                frames[closed].zero = zero_quantifier(&chars, at + 1);
                at += 1;
            }
            _ => at += 1,
        }
    }
    (open.len() == 1).then_some((frames, captures))
}

fn skip_escape(chars: &[char], at: usize) -> usize {
    if chars.get(at + 1) != Some(&'Q') {
        return at + 2;
    }
    let mut end = at + 2;
    while end < chars.len() && !(chars[end] == '\\' && chars.get(end + 1) == Some(&'E')) {
        end += 1;
    }
    end + 2
}

fn skip_class(chars: &[char], start: usize) -> Option<usize> {
    let mut depth = 0;
    let mut at = start;
    while at < chars.len() {
        match chars[at] {
            '\\' => at += 1,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// Reads the `(` at `at`: a capturing group, a named one or a non-capturing one is entered, a
/// flag group is skipped, and anything else (a look-around, an atomic group) is unknown.
fn open_group(
    chars: &[char],
    at: usize,
    frames: &mut Vec<Frame>,
    captures: &mut Captures,
    open: &mut Vec<usize>,
) -> Option<usize> {
    let rest: String = chars[at + 1..].iter().collect();
    let (name, capture, consumed) = if let Some(named) = rest.strip_prefix("?<") {
        let name: String = named.chars().take_while(char::is_ascii_alphanumeric).collect();
        let terminated = named[name.len()..].starts_with('>');
        if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_alphabetic()) || !terminated {
            return None;
        }
        let length = "?<".len() + name.len() + 1;
        (Some(name), true, length)
    } else if rest.starts_with("?:") {
        (None, false, 2)
    } else if let Some(flags) = rest.strip_prefix('?') {
        let end = flags.find(|c: char| !(c.is_ascii_alphabetic() || c == '-'))?;
        return match flags[end..].chars().next()? {
            ')' => Some(at + 1 + 1 + end + 1),
            ':' => enter(frames, open, None, at + 1 + 1 + end + 1, captures, false),
            _ => None,
        };
    } else {
        (None, true, 0)
    };
    enter(frames, open, name, at + 1 + consumed, captures, capture)
}

fn enter(
    frames: &mut Vec<Frame>,
    open: &mut Vec<usize>,
    name: Option<String>,
    next: usize,
    captures: &mut Captures,
    capture: bool,
) -> Option<usize> {
    frames.push(Frame {
        parent: *open.last()?,
        alternation: false,
        zero: false,
    });
    open.push(frames.len() - 1);
    if capture {
        captures.push((name, frames.len() - 1));
    }
    Some(next)
}

/// Whether the quantifier at `at` lets its group match zero times.
fn zero_quantifier(chars: &[char], at: usize) -> bool {
    match chars.get(at) {
        Some('?' | '*') => true,
        Some('{') => chars.get(at + 1) == Some(&'0'),
        _ => false,
    }
}
