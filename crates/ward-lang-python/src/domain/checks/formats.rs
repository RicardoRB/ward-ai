//! `%` formatting and `str.format` calls whose string and arguments disagree.
use crate::domain::syntax::BINARY_PARTS;
use super::helpers::of_kinds;
use super::support::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The parts of `text` between top-level `separator`s, untrimmed and empty parts kept.
pub(super) fn split_on(text: &str, separator: char) -> Vec<String> {
    let (mut parts, mut current, mut depth, mut quote) = (Vec::new(), String::new(), 0_i32, None);
    for c in text.chars() {
        let outside = quote.is_none() && depth == 0;
        if outside && c == separator {
            parts.push(std::mem::take(&mut current));
            continue;
        }
        current.push(c);
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None => depth += nesting(c),
        }
    }
    parts.push(current);
    parts
}

fn nesting(c: char) -> i32 {
    match c {
        '(' | '{' | '[' => 1,
        ')' | '}' | ']' => -1,
        _ => 0,
    }
}

fn is_string_literal(text: &str) -> bool {
    let (first, last) = (text.chars().next(), text.chars().last());
    text.chars().count() >= 2 && matches!(first, Some('"' | '\'')) && first == last
}

fn enclosed_by(text: &str, open: char, close: char) -> bool {
    if !text.starts_with(open) || !text.ends_with(close) || text.chars().count() < 2 {
        return false;
    }
    let (mut depth, mut quote) = (0_i32, None);
    for (at, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None => depth += nesting(c),
        }
        if depth == 0 {
            return at + c.len_utf8() == text.len();
        }
    }
    false
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Tuple,
    Dict,
    Str,
    Other,
}

struct Argument {
    kind: Kind,
    count: usize,
    keys: Option<Vec<String>>,
}

impl Argument {
    const fn new(kind: Kind) -> Self {
        Self {
            kind,
            count: 0,
            keys: None,
        }
    }

    fn of(source: &str) -> Self {
        if is_string_literal(source) {
            Self::new(Kind::Str)
        } else if enclosed_by(source, '(', ')') {
            Self::tuple(&source[1..source.len() - 1])
        } else if enclosed_by(source, '{', '}') {
            Self::dict(&source[1..source.len() - 1])
        } else {
            Self::new(Kind::Other)
        }
    }

    fn tuple(inner: &str) -> Self {
        if inner.is_empty() {
            return Self::new(Kind::Tuple);
        }
        let items = split_on(inner, ',');
        let trailing = inner.ends_with(',');
        if (!trailing && items.len() == 1) || items.iter().any(|i| i.starts_with('*')) {
            return Self::new(Kind::Other);
        }
        Self {
            kind: Kind::Tuple,
            count: if trailing {
                items.len() - 1
            } else {
                items.len()
            },
            keys: None,
        }
    }

    fn dict(inner: &str) -> Self {
        let mut keys = Vec::new();
        for item in split_on(inner, ',').iter().filter(|i| !i.is_empty()) {
            let key = split_on(item, ':').swap_remove(0);
            if !is_string_literal(&key) {
                return Self::new(Kind::Dict);
            }
            keys.push(key[1..key.len() - 1].to_owned());
        }
        Self {
            kind: Kind::Dict,
            count: 0,
            keys: Some(keys),
        }
    }
}

#[derive(Default)]
pub(super) struct PercentString {
    pub(super) named: Vec<String>,
    pub(super) positional: usize,
    incomplete: bool,
    unsupported: bool,
    seen: Seen,
}

/// What the placeholders of a format string held.
#[derive(Default)]
struct Seen {
    star: bool,
    numeric: bool,
}

const CONVERSIONS: &str = "diouxXeEfFgGcrsa";
const NUMERIC: &str = "diouxXeEfFgG";

impl PercentString {
    pub(super) fn parse(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let mut parsed = Self::default();
        let mut index = 0;
        while index < chars.len() && !parsed.incomplete {
            index += 1;
            if chars[index - 1] == '%' {
                index = parsed.placeholder(&chars, index);
            }
        }
        parsed
    }

    fn placeholder(&mut self, chars: &[char], start: usize) -> usize {
        let at = |i: usize, c: char| chars.get(i) == Some(&c);
        if at(start, '%') {
            return start + 1;
        }
        let mut index = start;
        let named = at(index, '(');
        if named {
            let Some(close) = chars[index..].iter().position(|c| *c == ')') else {
                self.incomplete = true;
                return chars.len();
            };
            self.named
                .push(chars[index + 1..index + close].iter().collect());
            index += close + 1;
        }
        index = skip(chars, index, |c| "#0- +".contains(c));
        index = self.width(chars, index);
        if at(index, '.') {
            index = self.width(chars, index + 1);
        }
        index = skip(chars, index, |c| "hlL".contains(c));
        self.conversion(chars, index, named)
    }

    fn width(&mut self, chars: &[char], index: usize) -> usize {
        if chars.get(index) == Some(&'*') {
            self.seen.star = true;
            self.positional += 1;
            return index + 1;
        }
        skip(chars, index, char::is_numeric)
    }

    fn conversion(&mut self, chars: &[char], index: usize, named: bool) -> usize {
        let Some(&c) = chars.get(index) else {
            self.incomplete = true;
            return index;
        };
        self.unsupported = self.unsupported || !CONVERSIONS.contains(c);
        self.positional += usize::from(!named);
        self.seen.numeric = self.seen.numeric || NUMERIC.contains(c);
        index + 1
    }
}

fn skip(chars: &[char], start: usize, wanted: impl Fn(char) -> bool) -> usize {
    let mut index = start;
    while index < chars.len() && wanted(chars[index]) {
        index += 1;
    }
    index
}

/// The content of a plain string literal with no quote inside.
fn literal_content(source: &str) -> Option<&str> {
    let body = source.trim_start_matches(|c| "rRbBuU".contains(c));
    let quote = body.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let inner = body.get(1..)?.strip_suffix(quote)?;
    (body.len() >= 2 && !inner.contains(quote)).then_some(inner)
}

fn percent_violates(problem: &str, format: &PercentString, arg: &Argument) -> bool {
    let named = !format.named.is_empty();
    match problem {
        "invalid" => format.incomplete,
        "unsupported" => format.unsupported,
        "star-mapping" => format.seen.star && arg.kind == Kind::Dict,
        "type-mismatch" => format.seen.numeric && arg.kind == Kind::Str,
        "expected-sequence" => !named && arg.kind == Kind::Dict && format.positional > 1,
        "mixed" => named && format.positional > 0,
        "expected-mapping" => named && arg.kind == Kind::Tuple,
        "count" => !named && arg.kind == Kind::Tuple && format.positional != arg.count,
        "unused-keys" => arg
            .keys
            .as_ref()
            .is_some_and(|keys| keys.iter().any(|k| !format.named.contains(k))),
        _ => {
            named
                && arg
                    .keys
                    .as_ref()
                    .is_some_and(|keys| !format.named.iter().all(|n| keys.contains(n)))
        }
    }
}

const PERCENT_PROBLEMS: [&str; 10] = [
    "invalid",
    "unsupported",
    "mixed",
    "expected-mapping",
    "star-mapping",
    "count",
    "unused-keys",
    "missing-keys",
    "type-mismatch",
    "expected-sequence",
];

/// A `"..." % argument` whose string and argument disagree in the way `problem` names, or `None`
/// when the problem is unknown.
pub fn percent_format(problem: String) -> Option<FindBoxed> {
    PERCENT_PROBLEMS.contains(&problem.as_str()).then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            of_kinds(root, &["expr"])
                .into_iter()
                .filter(|visit| {
                    let kids = &visit.node.children;
                    kids.len() == BINARY_PARTS
                        && text(&kids[1]) == "%"
                        && literal_content(&text(&kids[0])).is_some_and(|content| {
                            percent_violates(
                                &problem,
                                &PercentString::parse(content),
                                &Argument::of(&text(&kids[2])),
                            )
                        })
                })
                .map(|visit| Hit::at(visit.node.span))
                .collect()
        }) as FindBoxed
    })
}

#[derive(Default)]
struct DotString {
    names: BTreeSet<String>,
    manual: BTreeSet<usize>,
    automatic: usize,
    invalid: bool,
    specs: Vec<String>,
}

impl DotString {
    fn parse(source: &str) -> Self {
        let mut parsed = Self::default();
        parsed.scan(source);
        parsed
    }

    fn scan(&mut self, source: &str) {
        let chars: Vec<char> = source.chars().collect();
        let mut index = 0;
        while index < chars.len() && !self.invalid {
            index = self.step(&chars, index);
        }
    }

    fn step(&mut self, chars: &[char], index: usize) -> usize {
        let current = chars[index];
        let doubled = chars.get(index + 1) == Some(&current);
        match current {
            '{' | '}' if doubled => index + 2,
            '{' => self.field(chars, index),
            '}' => {
                self.invalid = true;
                index
            }
            _ => index + 1,
        }
    }

    fn field(&mut self, chars: &[char], open: usize) -> usize {
        let Some(close) = closing_brace(chars, open) else {
            self.invalid = true;
            return chars.len();
        };
        let content: String = chars[open + 1..close].iter().collect();
        let split = content.find([':', '!']);
        self.name(split.map_or(content.as_str(), |s| &content[..s]));
        if let Some(at) = split.filter(|s| content[*s..].starts_with(':')) {
            let spec = &content[at + 1..];
            self.specs.push(spec.to_owned());
            self.scan(spec);
        }
        close + 1
    }

    fn name(&mut self, field: &str) {
        let name = field.find(['.', '[']).map_or(field, |e| &field[..e]);
        if name.is_empty() {
            self.automatic += 1;
        } else if name.chars().all(char::is_numeric) {
            self.manual.insert(name.parse().unwrap_or(usize::MAX));
        } else {
            self.names.insert(name.to_owned());
        }
    }

    fn highest(&self) -> Option<usize> {
        self.manual.iter().next_back().copied()
    }
}

fn closing_brace(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (index, c) in chars.iter().enumerate().skip(open) {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

struct Call {
    format: DotString,
    positional: usize,
    keywords: Vec<String>,
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn call_of(source: &str) -> Option<Call> {
    let quote = source
        .char_indices()
        .find(|(_, c)| !"rRbBuU".contains(*c))
        .filter(|(_, c)| *c == '"' || *c == '\'')?;
    let (start, kind) = quote;
    let close = start + 1 + source[start + 1..].find(kind)?;
    let rest = source[close + 1..].strip_prefix(".format(")?;
    let args = rest.strip_suffix(')')?;
    let items = if args.is_empty() {
        Vec::new()
    } else {
        split_on(args, ',')
    };
    let (mut positional, mut keywords) = (0, Vec::new());
    // A trailing comma leaves an empty last item, which is no argument.
    for item in items.iter().filter(|item| !item.trim().is_empty()) {
        if item.starts_with('*') {
            return None;
        }
        match item.find('=') {
            Some(eq) if eq > 0 && !item[eq + 1..].starts_with('=') && is_name(&item[..eq]) => {
                keywords.push(item[..eq].to_owned());
            }
            _ => positional += 1,
        }
    }
    Some(Call {
        format: DotString::parse(&source[start + 1..close]),
        positional,
        keywords,
    })
}

fn bad_type(spec: &str) -> bool {
    spec.chars()
        .last()
        .is_some_and(|c| c.is_alphabetic() && !"bcdeEfFgGnosxX%".contains(c))
}

fn dot_violates(problem: &str, call: &Call) -> bool {
    let format = &call.format;
    match problem {
        "invalid" => format.invalid,
        "unused-named" => call.keywords.iter().any(|k| !format.names.contains(k)),
        "unused-positional" => {
            call.positional > format.automatic.max(format.highest().map_or(0, |h| h + 1))
        }
        "missing" => {
            format.automatic > call.positional
                || format.highest().is_some_and(|h| h >= call.positional)
                || !format.names.iter().all(|n| call.keywords.contains(n))
        }
        "mixed" => format.automatic > 0 && !format.manual.is_empty(),
        _ => format.specs.iter().any(|s| bad_type(s)),
    }
}

const DOT_PROBLEMS: [&str; 6] = [
    "invalid",
    "unused-named",
    "unused-positional",
    "missing",
    "mixed",
    "bad-character",
];

/// A `"...".format(...)` call whose string and arguments disagree in the way `problem` names, or
/// `None` when the problem is unknown.
pub fn dot_format(problem: String) -> Option<FindBoxed> {
    DOT_PROBLEMS.contains(&problem.as_str()).then(|| {
        Box::new(move |root: &SyntaxNode, _: &_| {
            of_kinds(root, &["atom_expr"])
                .into_iter()
                .filter(|v| call_of(&text(v.node)).is_some_and(|c| dot_violates(&problem, &c)))
                .map(|v| Hit::at(v.node.span))
                .collect()
        }) as FindBoxed
    })
}
