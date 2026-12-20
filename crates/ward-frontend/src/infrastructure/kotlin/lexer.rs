//! The Kotlin lexer: a port of `KotlinLexer.g4`, longest match with ties to the earlier rule, its
//! four modes, and the dollar count of each open string literal.

use super::literals::{CODE_LITERALS, code_point_len, is_digit, is_letter, number};
use super::token::T;

/// The quotes that open or close a multi-line string.
const TRIPLE_QUOTE_LEN: usize = 3;
/// `'x'`: the quote, the character and the quote.
const PLAIN_CHARACTER_LEN: usize = 3;
/// `'\n'`: the quote, the backslash, the escaped character and the quote.
const ESCAPED_CHARACTER_LEN: usize = 4;
/// The hexadecimal digits of a `\uXXXX` escape.
const UNICODE_DIGITS: usize = 4;
/// Where the digits of a `\uXXXX` escape start in a character literal: after `'\u`.
const UNICODE_DIGITS_AT: usize = 3;
/// `'\uXXXX'`: the quote, `\u`, the digits and the quote.
const UNICODE_CHARACTER_LEN: usize = UNICODE_DIGITS_AT + UNICODE_DIGITS + 1;
/// The backslash and the letter that open an escape in a string.
const ESCAPE_PREFIX_LEN: usize = 2;

/// A token the lexer produced, with the position `SyntaxSpans` reads.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lexeme {
    pub(super) t: T,
    /// Index of the first code point.
    pub(super) start: usize,
    /// Number of code points.
    pub(super) len: usize,
    pub(super) line: usize,
    /// 0-based code-point column.
    pub(super) col: usize,
    /// A comment on the hidden channel.
    pub(super) hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Default,
    Inside,
    LineString,
    MultiLineString,
}

/// What a matched token does to the mode stack.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    None,
    Skip,
    Hidden,
    Push(Mode),
    Pop,
    /// `RCURL` of the default mode: pops when the stack is not empty.
    PopIfAny,
    /// A string opener: records its dollars, then pushes the string mode.
    Open(Mode),
    /// A `$` run in a string that may interpolate; the text type it becomes otherwise.
    Interpolate(T, bool),
}

struct Lexer<'a> {
    cs: &'a [char],
    i: usize,
    line: usize,
    col: usize,
    mode: Mode,
    stack: Vec<Mode>,
    dollars: Vec<(usize, usize)>,
}

/// The tokens of `cs`, ending with `EOF`, or the 1-based line and column of a character no rule
/// matches.
pub(super) fn lex(cs: &[char]) -> Result<Vec<Lexeme>, (usize, usize)> {
    let mut lexer = Lexer {
        cs,
        i: 0,
        line: 1,
        col: 0,
        mode: Mode::Default,
        stack: Vec::new(),
        dollars: Vec::new(),
    };
    let mut out = Vec::new();
    while lexer.i < cs.len() {
        let Some((t, len, action)) = lexer.next_token() else {
            return Err((lexer.line, lexer.col + 1));
        };
        lexer.emit(t, len, action, &mut out);
    }
    out.push(Lexeme {
        t: T::Eof,
        start: cs.len(),
        len: 0,
        line: lexer.line,
        col: lexer.col,
        hidden: false,
    });
    Ok(out)
}

// Reading tokens and trivia.
impl Lexer<'_> {
    fn at(&self, k: usize) -> Option<char> {
        self.cs.get(self.i + k).copied()
    }

    fn next_token(&self) -> Option<(T, usize, Action)> {
        match self.mode {
            Mode::Default | Mode::Inside => self.code(),
            Mode::LineString => self.line_string(),
            Mode::MultiLineString => self.multi_line_string(),
        }
    }

    fn emit(&mut self, t: T, len: usize, action: Action, out: &mut Vec<Lexeme>) {
        let (mut t, mut len) = (t, len);
        match action {
            Action::Push(mode) => self.push(mode),
            Action::Pop => self.pop(),
            Action::PopIfAny => {
                if !self.stack.is_empty() {
                    self.pop();
                }
            }
            Action::Open(mode) => {
                let run = self.cs[self.i..].iter().take_while(|&&c| c == '$').count();
                let depth = self.stack.len();
                self.dollars.retain(|&(d, _)| d != depth);
                self.dollars.push((depth, run.max(1)));
                self.push(mode);
            }
            Action::Interpolate(text, expr) => {
                let run = self.cs[self.i..].iter().take_while(|&&c| c == '$').count();
                let depth = self.stack.len().saturating_sub(1);
                let need = self
                    .dollars
                    .iter()
                    .find(|&&(d, _)| d == depth)
                    .map_or(1, |&(_, n)| n);
                if run == need {
                    if expr {
                        self.push(Mode::Default);
                    }
                } else {
                    t = text;
                    len = if run > need { run - need } else { run };
                }
            }
            Action::None | Action::Skip | Action::Hidden => {}
        }
        if action != Action::Skip {
            out.push(Lexeme {
                t,
                start: self.i,
                len,
                line: self.line,
                col: self.col,
                hidden: action == Action::Hidden,
            });
        }
        for _ in 0..len {
            if self.cs[self.i] == '\n' {
                self.line += 1;
                self.col = 0;
            } else {
                self.col += 1;
            }
            self.i += 1;
        }
    }

    fn push(&mut self, mode: Mode) {
        self.stack.push(self.mode);
        self.mode = mode;
    }

    fn pop(&mut self) {
        if let Some(mode) = self.stack.pop() {
            self.mode = mode;
        }
    }

    /// The default and `Inside` modes: the same tokens, but `Inside` skips newlines and moves the
    /// mode stack on parentheses and brackets.
    fn code(&self) -> Option<(T, usize, Action)> {
        let inside = self.mode == Mode::Inside;
        let c = self.at(0)?;
        if let Some(hit) = self.trivia(c, inside) {
            return Some(hit);
        }
        let mut best: Option<(T, usize)> = None;
        let mut offer = |t: T, len: usize| {
            if len > 0 && best.is_none_or(|(bt, bl)| len > bl || (len == bl && rank(t) < rank(bt)))
            {
                best = Some((t, len));
            }
        };
        for &(text, t) in CODE_LITERALS {
            if self.starts_with(text) {
                offer(t, code_point_len(text));
            }
        }
        self.words(&mut offer);
        number(&self.cs[self.i..], &mut offer);
        offer(T::CharacterLiteral, self.character());
        let quotes = self.cs[self.i..].iter().take_while(|&&c| c == '$').count();
        if self.at(quotes) == Some('"') {
            offer(T::QuoteOpen, quotes + 1);
            if self.at(quotes + 1) == Some('"') && self.at(quotes + 2) == Some('"') {
                offer(T::TripleQuoteOpen, quotes + TRIPLE_QUOTE_LEN);
            }
        }
        if !inside && c == '$' {
            offer(T::FieldIdentifier, self.identifier(1).map_or(0, |n| n + 1));
        }
        offer(T::NotIs, self.negated("!is"));
        offer(T::NotIn, self.negated("!in"));
        let (t, len) = best?;
        Some((t, len, code_action(t, inside)))
    }

    /// Comments, blanks and newlines.
    fn trivia(&self, c: char, inside: bool) -> Option<(T, usize, Action)> {
        if c == '#' && self.at(1) == Some('!') && !inside {
            return Some((T::Nl, self.to_line_end(), Action::Hidden));
        }
        if c == '/' && self.at(1) == Some('/') {
            return Some((T::Nl, self.to_line_end(), Action::Hidden));
        }
        if c == '/'
            && self.at(1) == Some('*')
            && let Some(len) = self.delimited_comment(self.i)
        {
            return Some((T::Nl, len, Action::Hidden));
        }
        if matches!(c, ' ' | '\t' | '\u{c}') {
            return Some((T::Nl, 1, Action::Skip));
        }
        let newline = match (c, self.at(1)) {
            ('\n', _) => 1,
            ('\r', Some('\n')) => 2,
            _ => 0,
        };
        if newline > 0 {
            let action = if inside { Action::Skip } else { Action::None };
            return Some((T::Nl, newline, action));
        }
        None
    }

    fn to_line_end(&self) -> usize {
        self.cs[self.i..]
            .iter()
            .take_while(|&&c| c != '\n' && c != '\r')
            .count()
    }

    /// The length of the nested comment starting at `from`, if it is closed.
    fn delimited_comment(&self, from: usize) -> Option<usize> {
        let mut j = from + 2;
        while j < self.cs.len() {
            if self.cs[j] == '*' && self.cs.get(j + 1) == Some(&'/') {
                return Some(j + 2 - from);
            }
            if self.cs[j] == '/'
                && self.cs.get(j + 1) == Some(&'*')
                && let Some(inner) = self.delimited_comment(j)
            {
                j += inner;
                continue;
            }
            j += 1;
        }
        None
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(k, ch)| self.at(k) == Some(ch))
    }
}

// Names, keywords and characters.
impl Lexer<'_> {
    /// The length of an identifier starting `k` code points ahead.
    fn identifier(&self, k: usize) -> Option<usize> {
        let first = self.at(k)?;
        if first == '`' {
            let body = self.cs[self.i + k + 1..]
                .iter()
                .take_while(|&&c| c != '`')
                .count();
            return (body > 0 && self.at(k + 1 + body) == Some('`')).then_some(body + 2);
        }
        if !(is_letter(first) || first == '_') {
            return None;
        }
        let rest = self.cs[self.i + k + 1..]
            .iter()
            .take_while(|&&c| is_letter(c) || c == '_' || is_digit(c))
            .count();
        Some(rest + 1)
    }

    /// Identifiers, labels and the jumps with a label.
    fn words(&self, offer: &mut impl FnMut(T, usize)) {
        if let Some(n) = self.identifier(0) {
            offer(T::Identifier, n);
            if self.at(n) == Some('@') {
                offer(T::LabelDefinition, n + 1);
            }
        }
        if self.at(0) == Some('@')
            && let Some(n) = self.identifier(1)
        {
            offer(T::LabelReference, n + 1);
        }
        for (word, t) in [
            ("return@", T::ReturnAt),
            ("continue@", T::ContinueAt),
            ("break@", T::BreakAt),
        ] {
            let n = code_point_len(word);
            if self.starts_with(word)
                && let Some(label) = self.identifier(n)
            {
                offer(t, n + label);
            }
        }
    }

    fn character(&self) -> usize {
        if self.at(0) != Some('\'') {
            return 0;
        }
        let mut best = if self.at(1).is_some() && self.at(2) == Some('\'') { PLAIN_CHARACTER_LEN } else { 0 };
        if self.at(1) == Some('\\') {
            let escaped = self.at(2);
            if matches!(
                escaped,
                Some('t' | 'b' | 'r' | 'n' | '\'' | '"' | '\\' | '$')
            ) && self.at(ESCAPED_CHARACTER_LEN - 1) == Some('\'')
            {
                best = best.max(ESCAPED_CHARACTER_LEN);
            }
            let hex = (UNICODE_DIGITS_AT..UNICODE_DIGITS_AT + UNICODE_DIGITS).all(|k| self.at(k).is_some_and(|c| c.is_ascii_hexdigit()));
            if escaped == Some('u') && hex && self.at(UNICODE_CHARACTER_LEN - 1) == Some('\'') {
                best = best.max(UNICODE_CHARACTER_LEN);
            }
        }
        best
    }

    /// `!is` or `!in` and the blanks and newlines after it.
    fn negated(&self, word: &str) -> usize {
        if !self.starts_with(word) {
            return 0;
        }
        let mut k = word.len();
        loop {
            match (self.at(k), self.at(k + 1)) {
                (Some(' ' | '\t' | '\u{c}' | '\n'), _) => k += 1,
                (Some('\r'), Some('\n')) => k += 2,
                _ => break,
            }
        }
        if k > word.len() { k } else { 0 }
    }
}

// String literals.
impl Lexer<'_> {
    fn line_string(&self) -> Option<(T, usize, Action)> {
        let c = self.at(0)?;
        match c {
            '"' => Some((T::QuoteClose, 1, Action::Pop)),
            '$' => Some(self.dollar(T::LineStrRef, T::LineStrExprStart, T::LineStrText)),
            '\\' => {
                self.at(1)?;
                let hex = (ESCAPE_PREFIX_LEN..ESCAPE_PREFIX_LEN + UNICODE_DIGITS).all(|k| self.at(k).is_some_and(|h| h.is_ascii_hexdigit()));
                let len = if self.at(1) == Some('u') && hex { ESCAPE_PREFIX_LEN + UNICODE_DIGITS } else { ESCAPE_PREFIX_LEN };
                Some((T::LineStrEscapedChar, len, Action::None))
            }
            _ => Some((T::LineStrText, self.text_run(), Action::None)),
        }
    }

    fn multi_line_string(&self) -> Option<(T, usize, Action)> {
        let c = self.at(0)?;
        match c {
            '"' => {
                let run = self.cs[self.i..].iter().take_while(|&&q| q == '"').count();
                if run >= TRIPLE_QUOTE_LEN {
                    Some((T::TripleQuoteClose, run, Action::Pop))
                } else {
                    Some((T::MultiLineStringQuote, run, Action::None))
                }
            }
            '$' => Some(self.dollar(
                T::MultiLineStrRef,
                T::MultiLineStrExprStart,
                T::MultiLineStrText,
            )),
            '\\' => {
                self.at(1)?;
                Some((T::MultiLineStrEscapedChar, 2, Action::None))
            }
            _ => Some((T::MultiLineStrText, self.text_run(), Action::None)),
        }
    }

    fn text_run(&self) -> usize {
        self.cs[self.i..]
            .iter()
            .take_while(|&&c| !matches!(c, '\\' | '"' | '$'))
            .count()
    }

    /// A `$` run in a string: a reference, the start of an expression, or one `$` of text.
    fn dollar(&self, reference: T, expr: T, text: T) -> (T, usize, Action) {
        let run = self.cs[self.i..].iter().take_while(|&&c| c == '$').count();
        if self.at(run) == Some('{') {
            return (expr, run + 1, Action::Interpolate(text, true));
        }
        if let Some(n) = self.identifier(run) {
            return (reference, run + n, Action::Interpolate(text, false));
        }
        (text, 1, Action::None)
    }
}

/// The rule order that breaks a tie between two matches of one length.
fn rank(t: T) -> usize {
    t as usize
}

fn code_action(t: T, inside: bool) -> Action {
    match t {
        T::Lparen | T::Lsquare => Action::Push(Mode::Inside),
        T::Lcurl => Action::Push(Mode::Default),
        T::Rcurl if !inside => Action::PopIfAny,
        T::Rparen | T::Rsquare if inside => Action::Pop,
        T::QuoteOpen => Action::Open(Mode::LineString),
        T::TripleQuoteOpen => Action::Open(Mode::MultiLineString),
        _ => Action::None,
    }
}
