//! The conditional compilation of the C# lexer (`CSharpPreprocessor`, `FalseBranchScanner`,
//! `DirectiveExpression`): directive lines and false branches are blanked before tree-sitter
//! parses, and each false branch with text in it becomes a `skipped` node.

use std::collections::HashSet;

/// The text tree-sitter parses, and what the blanking hid from it.
pub(super) struct Prepared {
    /// The source with every directive line and false branch replaced by spaces; line breaks and
    /// byte offsets stay where they were.
    pub(super) text: String,
    /// Byte ranges of the false branches whose text is not blank.
    pub(super) skipped: Vec<(usize, usize)>,
    /// Byte ranges of the `//` comments that a directive line puts on the hidden channel.
    pub(super) comments: Vec<(usize, usize)>,
}

fn is_break(c: char) -> bool {
    matches!(c, '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// A conditional or symbol directive of a file, wherever it stands: also inside a false branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directive {
    /// The byte where its `#` stands.
    pub start: usize,
    /// What it does.
    pub kind: DirectiveKind,
}

/// What a directive does, with the text after its keyword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectiveKind {
    /// `#if`.
    If(String),
    /// `#elif`.
    Elif(String),
    /// `#else`.
    Else,
    /// `#endif`.
    Endif,
    /// `#define`.
    Define(String),
    /// `#undef`.
    Undefine(String),
}

/// The conditional and symbol directives of `text`, in order.
#[must_use]
pub fn directives(text: &str) -> Vec<Directive> {
    let mut scan = Scan::new(text, HashSet::new());
    scan.survey = Some(Vec::new());
    scan.code(false);
    scan.survey.unwrap_or_default()
}

/// The value of the condition of an `#if` or `#elif` where `symbol` says whether a symbol is
/// defined, none for one it cannot tell; none when the value of the condition depends on such a
/// symbol.
#[must_use]
pub fn evaluate(condition: &str, symbol: &dyn Fn(&str) -> Option<bool>) -> Option<bool> {
    Expr { tokens: directive_tokens(condition), pos: 0, symbol }.or()
}

/// Blanks the directives and false branches of `text`.
pub(super) fn prepare(text: &str) -> Prepared {
    prepare_with(text, &[])
}

/// [`prepare`] for a build that defines `symbols`, besides what the file defines.
pub(super) fn prepare_with(text: &str, symbols: &[String]) -> Prepared {
    let mut scan = Scan::new(text, symbols.iter().cloned().collect());
    scan.code(false);
    let mut bytes = text.as_bytes().to_vec();
    for &(s, e) in &scan.blank {
        for b in &mut bytes[s..e] {
            if *b != b'\n' && *b != b'\r' {
                *b = b' ';
            }
        }
    }
    Prepared {
        // Every blanked byte is ASCII, so the bytes stay valid UTF-8 at the same offsets.
        text: String::from_utf8(bytes).unwrap_or_else(|_| text.to_string()),
        skipped: scan.skipped,
        comments: scan.comments,
    }
}

struct Scan<'a> {
    text: &'a str,
    pos: usize,
    blank: Vec<(usize, usize)>,
    skipped: Vec<(usize, usize)>,
    comments: Vec<(usize, usize)>,
    symbols: HashSet<String>,
    condition: Vec<bool>,
    taken: Vec<bool>,
    /// The directives seen, when the scan lists them instead of skipping the false branches.
    survey: Option<Vec<Directive>>,
}

impl<'a> Scan<'a> {
    fn new(text: &'a str, symbols: HashSet<String>) -> Self {
        Self {
            text,
            pos: 0,
            blank: Vec::new(),
            skipped: Vec::new(),
            comments: Vec::new(),
            symbols,
            condition: Vec::new(),
            taken: Vec::new(),
            survey: None,
        }
    }
}

// The cursor and the code it passes over.
impl Scan<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    fn at(&self, s: &str) -> bool {
        self.text[self.pos..].starts_with(s)
    }

    fn bump(&mut self) {
        if let Some(c) = self.peek() {
            self.pos += c.len_utf8();
        }
    }

    /// Code until the end, or, inside an interpolation hole, until its closing brace.
    fn code(&mut self, hole: bool) {
        let mut depth = 0_usize;
        while let Some(c) = self.peek() {
            match c {
                ':' if hole && depth == 0 => {
                    if self.at("::") {
                        self.pos += 2;
                    } else {
                        self.format_text();
                        return;
                    }
                }
                '#' => self.directive(),
                '/' if self.at("//") => self.line_comment(),
                '/' if self.at("/*") => self.block_comment(),
                '\'' => self.char_literal(),
                '"' | '@' | '$' if self.string() => {}
                '(' | '[' | '{' => {
                    depth += 1;
                    self.bump();
                }
                ')' | ']' | '}' => {
                    if hole && depth == 0 {
                        return;
                    }
                    depth = depth.saturating_sub(1);
                    self.bump();
                }
                _ => self.bump(),
            }
        }
    }

    /// The format of an interpolation hole, as in `{total:#,##0}`: text up to the closing brace.
    fn format_text(&mut self) {
        while self.peek().is_some_and(|c| c != '}' && c != '"') {
            self.bump();
        }
    }

    fn line_comment(&mut self) {
        while self.peek().is_some_and(|c| !is_break(c)) {
            self.bump();
        }
    }

    fn block_comment(&mut self) {
        self.pos += 2;
        while self.peek().is_some() && !self.at("*/") {
            self.bump();
        }
        if self.at("*/") {
            self.pos += 2;
        }
    }

    fn char_literal(&mut self) {
        self.bump();
        while let Some(c) = self.peek() {
            if is_break(c) {
                return;
            }
            self.bump();
            match c {
                '\\' => self.bump(),
                '\'' => return,
                _ => {}
            }
        }
    }
}

// String literals.
impl Scan<'_> {
    /// Reads a string literal at the cursor; false when none starts here.
    fn string(&mut self) -> bool {
        let rest = &self.text[self.pos..];
        let dollars = rest.chars().take_while(|&c| c == '$').count();
        let after = &rest[dollars..];
        if dollars > 0 && after.starts_with("\"\"\"") {
            self.pos += dollars;
            self.raw_string();
        } else if rest.starts_with("$@\"") || rest.starts_with("@$\"") {
            self.pos += "$@\"".len();
            self.interpolated(true);
        } else if rest.starts_with("$\"") {
            self.pos += 2;
            self.interpolated(false);
        } else if rest.starts_with("@\"") {
            self.pos += 2;
            self.verbatim();
        } else if rest.starts_with("\"\"\"") {
            self.raw_string();
        } else if rest.starts_with('"') {
            self.bump();
            self.regular();
        } else {
            return false;
        }
        true
    }

    fn regular(&mut self) {
        while let Some(c) = self.peek() {
            if is_break(c) {
                return;
            }
            self.bump();
            match c {
                '\\' => self.bump(),
                '"' => return,
                _ => {}
            }
        }
    }

    fn verbatim(&mut self) {
        while let Some(c) = self.peek() {
            self.bump();
            if c == '"' {
                if self.peek() == Some('"') {
                    self.bump();
                } else {
                    return;
                }
            }
        }
    }

    fn raw_string(&mut self) {
        let quotes = self.text[self.pos..]
            .chars()
            .take_while(|&c| c == '"')
            .count();
        self.pos += quotes;
        let close = "\"".repeat(quotes);
        while self.peek().is_some() && !self.at(&close) {
            self.bump();
        }
        self.pos = (self.pos + quotes).min(self.text.len());
    }

    fn interpolated(&mut self, verbatim: bool) {
        while let Some(c) = self.peek() {
            if !verbatim && is_break(c) {
                return;
            }
            match c {
                '"' if verbatim && self.at("\"\"") => self.pos += 2,
                '"' => {
                    self.bump();
                    return;
                }
                '\\' if !verbatim => {
                    self.bump();
                    self.bump();
                }
                '{' if self.at("{{") => self.pos += 2,
                '}' if self.at("}}") => self.pos += 2,
                '{' => {
                    self.bump();
                    self.code(true);
                    self.bump();
                }
                _ => self.bump(),
            }
        }
    }
}

// Preprocessor directives.
impl Scan<'_> {
    /// A directive from `#` to the end of its line; the line break is consumed with it.
    fn directive(&mut self) {
        let start = self.pos;
        while self.peek().is_some_and(|c| !is_break(c)) {
            self.bump();
        }
        let line_end = self.pos;
        self.blank.push((start, line_end));
        self.line_break();
        let line = &self.text[start + 1..line_end];
        let rest = line.trim_start_matches([' ', '\t', '\u{b}', '\u{c}']);
        let keyword: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let after = &rest[keyword.len()..];
        let after_start = line_end - after.len();
        if self.survey.is_some() {
            self.list(start, &keyword, after);
            return;
        }
        let skip = match keyword.as_str() {
            "define" | "undef" => {
                self.define(keyword == "define", after);
                false
            }
            "if" => self.branch(false, Some(after)),
            "elif" => self.branch(true, Some(after)),
            "else" => self.branch(true, None),
            "endif" => {
                self.condition.pop();
                self.taken.pop();
                false
            }
            "region" | "endregion" => false,
            "pragma" | "nullable" | "error" | "warning" if after.starts_with([' ', '\t']) => false,
            _ => {
                self.directive_comment(after, after_start);
                false
            }
        };
        if skip {
            self.false_branch();
        }
    }

    fn list(&mut self, start: usize, keyword: &str, after: &str) {
        let kind = match keyword {
            "if" => DirectiveKind::If(after.to_owned()),
            "elif" => DirectiveKind::Elif(after.to_owned()),
            "else" => DirectiveKind::Else,
            "endif" => DirectiveKind::Endif,
            "define" | "undef" => {
                let Some(symbol) = defined_symbol(after) else { return };
                if keyword == "define" { DirectiveKind::Define(symbol) } else { DirectiveKind::Undefine(symbol) }
            }
            _ => return,
        };
        if let Some(found) = &mut self.survey {
            found.push(Directive { start, kind });
        }
    }

    fn line_break(&mut self) {
        if self.at("\r\n") {
            self.pos += 2;
        } else if self.peek().is_some_and(is_break) {
            self.bump();
        }
    }

    /// A `//` comment on a directive line that the preprocessor does not read: it is hidden.
    fn directive_comment(&mut self, after: &str, after_start: usize) {
        let mut in_string = false;
        for (i, c) in after.char_indices() {
            if c == '"' {
                in_string = !in_string;
            } else if !in_string && after[i..].starts_with("//") {
                self.comments.push((after_start + i, after_start + after.len()));
                return;
            }
        }
    }

    fn active(&self) -> bool {
        self.condition.last().copied().unwrap_or(true)
    }

    fn define(&mut self, add: bool, after: &str) {
        let Some(symbol) = defined_symbol(after) else {
            return;
        };
        if self.active() {
            if add {
                self.symbols.insert(symbol);
            } else {
                self.symbols.remove(&symbol);
            }
        }
    }

    /// `#if`, `#elif` (with a condition) and `#else`; true when the branch is false.
    fn branch(&mut self, continuing: bool, condition: Option<&str>) -> bool {
        let already = continuing && self.taken.pop().unwrap_or(false);
        if continuing {
            self.condition.pop();
        }
        let wanted = !already
            && self.active()
            && condition.is_none_or(|text| evaluate(text, &|symbol| Some(self.symbols.contains(symbol))) == Some(true));
        self.condition.push(wanted);
        self.taken.push(already || wanted || condition.is_none());
        !wanted
    }

    /// Consumes a false branch up to the directive at a line start that ends it.
    fn false_branch(&mut self) {
        let start = self.pos;
        let mut depth = 1_i32;
        let mut line_start = true;
        while let Some(c) = self.peek() {
            if is_break(c) {
                self.line_break();
                line_start = true;
            } else if line_start && (c == ' ' || c == '\t') {
                self.bump();
            } else if line_start && c == '#' {
                let rest = self.text[self.pos + 1..].trim_start_matches([' ', '\t']);
                let keyword: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
                match keyword.as_str() {
                    "if" => depth += 1,
                    "endif" => depth -= 1,
                    _ => {}
                }
                let ends = depth == 0 || (depth == 1 && (keyword == "else" || keyword == "elif"));
                if ends {
                    break;
                }
                line_start = false;
                self.bump();
            } else {
                line_start = false;
                self.bump();
            }
        }
        self.blank.push((start, self.pos));
        if !self.text[start..self.pos].trim().is_empty() {
            self.skipped.push((start, self.pos));
        }
    }
}

/// The symbol that `#define` or `#undef` names.
fn defined_symbol(after: &str) -> Option<String> {
    directive_tokens(after).into_iter().find(|t| {
        t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && t != "true" && t != "false"
    })
}

/// The tokens of a directive line after its keyword, without whitespace and `//` comments.
fn directive_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            tokens.push(chars[start..i].iter().collect());
        } else {
            let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
            if matches!(two.as_str(), "==" | "!=" | "&&" | "||") {
                tokens.push(two);
                i += 2;
            } else {
                tokens.push(c.to_string());
                i += 1;
            }
        }
    }
    tokens
}

/// The condition of `#if` and `#elif`, as `DirectiveExpression` evaluates it, where a symbol may
/// be one that is not known to be defined or not.
struct Expr<'s> {
    tokens: Vec<String>,
    pos: usize,
    symbol: &'s dyn Fn(&str) -> Option<bool>,
}

impl Expr<'_> {
    fn peek(&self) -> &str {
        self.tokens.get(self.pos).map_or("", String::as_str)
    }

    fn or(&mut self) -> Option<bool> {
        let mut value = self.and();
        while self.peek() == "||" {
            self.pos += 1;
            value = either(self.and(), value, true);
        }
        value
    }

    fn and(&mut self) -> Option<bool> {
        let mut value = self.equality();
        while self.peek() == "&&" {
            self.pos += 1;
            value = either(self.equality(), value, false);
        }
        value
    }

    fn equality(&mut self) -> Option<bool> {
        let value = self.unary();
        match self.peek() {
            "==" => {
                self.pos += 1;
                let other = self.unary();
                value.zip(other).map(|(a, b)| a == b)
            }
            "!=" => {
                self.pos += 1;
                let other = self.unary();
                value.zip(other).map(|(a, b)| a != b)
            }
            _ => value,
        }
    }

    fn unary(&mut self) -> Option<bool> {
        if self.peek() == "!" {
            self.pos += 1;
            return self.unary().map(|value| !value);
        }
        self.primary()
    }

    fn primary(&mut self) -> Option<bool> {
        let token = self.peek().to_string();
        match token.as_str() {
            "true" => {
                self.pos += 1;
                Some(true)
            }
            "(" => {
                self.pos += 1;
                let value = self.or();
                if self.peek() == ")" {
                    self.pos += 1;
                }
                value
            }
            "false" => {
                self.pos += 1;
                Some(false)
            }
            t if t.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') => {
                self.pos += 1;
                (self.symbol)(t)
            }
            _ => Some(false),
        }
    }
}

/// `a || b` when `wins` is true, `a && b` when it is false: one side that is `wins` decides.
fn either(a: Option<bool>, b: Option<bool>, wins: bool) -> Option<bool> {
    if a == Some(wins) || b == Some(wins) { Some(wins) } else { a.and(b).map(|_| !wins) }
}

#[cfg(test)]
mod tests {
    use super::{DirectiveKind, directives, evaluate, prepare, prepare_with};

    #[test]
    fn the_directives_of_false_branches_are_listed_and_those_in_strings_are_not() {
        let text = "#define A\n#if B\n#if C\n#endif\n#else\n#endif\nvar s = @\"\n#if X\n\";\n";
        let kinds: Vec<DirectiveKind> = directives(text).into_iter().map(|d| d.kind).collect();
        assert_eq!(kinds, [DirectiveKind::Define("A".to_owned()), DirectiveKind::If(" B".to_owned()), DirectiveKind::If(" C".to_owned()), DirectiveKind::Endif, DirectiveKind::Else, DirectiveKind::Endif]);
    }

    #[test]
    fn a_condition_over_a_symbol_that_is_not_known_is_decided_when_the_other_side_decides() {
        let symbols = |name: &str| (name != "X").then_some(name == "A");
        let of = |condition: &str| evaluate(condition, &symbols);
        assert_eq!((of("A"), of("!A"), of("X"), of("!X")), (Some(true), Some(false), None, None));
        assert_eq!((of("A || X"), of("B || X"), of("B && X"), of("A && X")), (Some(true), None, Some(false), None));
        assert_eq!((of("X == A"), of("A != B")), (None, Some(true)));
    }

    #[test]
    fn the_symbols_of_a_build_keep_their_branch() {
        let text = "#if NET\ny\n#else\nz\n#endif\n";
        assert_eq!(prepare_with(text, &["NET".to_owned()]).text.split_whitespace().collect::<Vec<_>>(), ["y"]);
        assert_eq!(prepare(text).text.split_whitespace().collect::<Vec<_>>(), ["z"]);
    }

    #[test]
    fn a_false_branch_is_skipped_and_the_true_one_kept() {
        let text = "#define A\nx\n#if B\ny\n#elif A && !B\nz\n#else\nw\n#endif\n";
        let p = prepare(text);
        let skipped: Vec<&str> = p.skipped.iter().map(|&(s, e)| &text[s..e]).collect();
        assert_eq!(skipped, ["y\n", "w\n"]);
        assert_eq!(p.text.split_whitespace().collect::<Vec<_>>(), ["x", "z"]);
        assert_eq!(p.text.len(), text.len());
    }

    #[test]
    fn a_hash_inside_a_string_is_no_directive() {
        let text = "var s = @\"\n#if X\n\";\n";
        assert_eq!(prepare(text).text, text);
    }

    #[test]
    fn a_line_directive_keeps_its_comment() {
        let text = "#line 5 // c\n";
        let p = prepare(text);
        assert_eq!(p.comments, [(8, 12)]);
    }
}
