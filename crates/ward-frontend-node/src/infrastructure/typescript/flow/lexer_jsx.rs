//! The JSX modes of the Flow lexer, and the lookahead of `JsxLookahead` that tells a JSX element
//! from a less-than sign or a Flow type parameter list.

use super::kind::Kind;
use super::lexer::{Action, Jsx, Lexer, Mode, Scan};
use super::lexer_literals::{is_digit, is_letter};

/// Token types after which a `<` is an operator, so no JSX element can start.
const NO_JSX_AFTER: &[Kind] = &[
    Kind::Identifier,
    Kind::NullLiteral,
    Kind::BooleanLiteral,
    Kind::This,
    Kind::CloseBracket,
    Kind::CloseParen,
    Kind::OctalIntegerLiteral,
    Kind::DecimalLiteral,
    Kind::HexIntegerLiteral,
    Kind::StringLiteral,
    Kind::PlusPlus,
    Kind::MinusMinus,
    Kind::JsxSelfCloseEnd,
    Kind::JsxClosingTagEnd,
];

const EXTENDS: &str = "extends";

/// The words after which a `<` can open a JSX element in a `.tsx` file; after any other word it
/// opens type parameters or arguments, or compares.
const BEFORE_AN_ELEMENT: [&str; 14] = [
    "return", "yield", "await", "case", "default", "else", "in", "of", "typeof", "void", "delete", "throw", "do",
    "instanceof",
];

fn is_jsx_name_start(c: char) -> bool {
    is_letter(c) || c == '$' || c == '_'
}

fn is_jsx_name_part(c: char) -> bool {
    is_jsx_name_start(c) || is_digit(c) || c == '-'
}

fn is_tag_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{c}')
}

/// The characters after a `<`, read by 1-based offset as ANTLR's `LA` reads them.
struct After<'a>(&'a [char]);

// Reading after a token.
impl After<'_> {
    fn la(&self, offset: usize) -> Option<char> {
        self.0.get(offset - 1).copied()
    }

    fn is(&self, offset: usize, c: char) -> bool {
        self.la(offset) == Some(c)
    }

    fn name_part(&self, offset: usize) -> bool {
        self.la(offset).is_some_and(is_jsx_name_part)
    }

    fn space(&self, offset: usize) -> bool {
        self.la(offset)
            .is_some_and(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
    }

    fn skip_name(&self, mut offset: usize) -> usize {
        while self.name_part(offset) {
            offset += 1;
        }
        offset
    }

    fn skip_spaces(&self, mut offset: usize) -> usize {
        while self.space(offset) {
            offset += 1;
        }
        offset
    }
}

// Deciding what follows.
impl After<'_> {
    /// A tag name, or `>` for a fragment; `<T,>` and `<T extends U>` are not JSX.
    fn starts_element(&self) -> bool {
        self.is(1, '>') || self.la(1).is_some_and(is_jsx_name_start) && !self.type_parameters()
    }

    fn type_parameters(&self) -> bool {
        let offset = self.skip_spaces(self.skip_name(1));
        self.is(offset, ',') || self.starts_word(offset, EXTENDS)
    }

    /// A Flow type parameter list: a name with a bound, a default, a comma or `extends`, or a name
    /// and `>` right before parameters that end in `=>` or a return type.
    fn starts_flow_type_parameters(&self) -> bool {
        let mut offset = self.skip_spaces(self.skip_name(1));
        if self.is(offset, '>') {
            offset = self.skip_spaces(offset + 1);
            return self.is(offset, '(') && self.parameters_end_in_arrow(offset);
        }
        self.is(offset, ':')
            || self.is(offset, '=')
            || self.is(offset, ',')
            || self.starts_word(offset, EXTENDS)
    }

    fn parameters_end_in_arrow(&self, open: usize) -> bool {
        let mut depth = 0_i64;
        let mut offset = open;
        while let Some(c) = self.la(offset) {
            depth += i64::from(c == '(');
            depth -= i64::from(c == ')');
            if depth == 0 {
                break;
            }
            offset += 1;
        }
        offset = self.skip_spaces(offset + 1);
        self.is(offset, ':') || self.is(offset, '=') && self.is(offset + 1, '>')
    }

    /// The `<T>(…)`, `<T = U>(…)` or `<T: U>` of a generic signature, which a return type or an
    /// arrow follows.
    fn starts_signature(&self) -> bool {
        let mut offset = self.skip_spaces(self.skip_name(1));
        if self.is(offset, '=') {
            return true;
        }
        if !self.is(offset, '>') {
            return false;
        }
        offset = self.skip_spaces(offset + 1);
        self.is(offset, '(') && self.parameters_end_in_arrow(offset)
    }

    fn starts_word(&self, offset: usize, word: &str) -> bool {
        word.chars()
            .enumerate()
            .all(|(i, c)| self.is(offset + i, c))
            && !self.name_part(offset + word.chars().count())
    }
}

impl Lexer<'_> {
    /// Tells whether the `<` at the current position starts a JSX element.
    pub(super) fn is_jsx_start(&self) -> bool {
        let position = self.last.is_none_or(|kind| !NO_JSX_AFTER.contains(&kind));
        let after = After(&self.chars[self.pos + 1..]);
        let generic = match self.jsx {
            Jsx::On => false,
            Jsx::Off => true,
            Jsx::Tsx => self.follows_a_name() || after.starts_signature(),
        };
        position && !generic && after.starts_element() && !(self.flow && after.starts_flow_type_parameters())
    }

    /// Whether the token before is a word that names something, such as the `get` of `get<T>` or
    /// any word after a `.`.
    fn follows_a_name(&self) -> bool {
        let (dotted, range) = &self.named;
        let word = &self.chars[range.clone()];
        let is_word = word.first().is_some_and(|&c| is_jsx_name_start(c));
        is_word && (*dotted || !BEFORE_AN_ELEMENT.contains(&word.iter().collect::<String>().as_str()))
    }

    fn jsx_name_len(&self) -> usize {
        match self.ch(0) {
            Some(c) if is_jsx_name_start(c) => {
                1 + self.chars[self.pos + 1..]
                    .iter()
                    .take_while(|&&c| is_letter(c) || is_digit(c) || matches!(c, '$' | '_' | '-'))
                    .count()
            }
            _ => 0,
        }
    }

    fn tag_space_len(&self) -> usize {
        self.chars[self.pos..]
            .iter()
            .take_while(|&&c| is_tag_space(c))
            .count()
    }

    pub(super) fn scan_jsx_tag(&self) -> Option<Scan> {
        let c = self.ch(0)?;
        match c {
            '>' => Some(Scan::with(
                Kind::JsxTagEnd,
                1,
                Action::PopPush(Mode::JsxChild),
            )),
            '/' => self.tag_slash(),
            '{' => Some(Scan::with(Kind::OpenBrace, 1, Action::JsxOpenBrace)),
            '.' => Some(Scan::new(Kind::Dot, 1)),
            ':' => Some(Scan::new(Kind::Colon, 1)),
            '=' => Some(Scan::new(Kind::Assign, 1)),
            '"' | '\'' => self
                .until(1, &c.to_string())
                .map(|len| Scan::new(Kind::JsxStringLiteral, len)),
            c if is_tag_space(c) => Some(Scan::new(Kind::WhiteSpaces, self.tag_space_len())),
            _ => self.tag_name(Kind::JsxIdentifier),
        }
    }

    fn tag_slash(&self) -> Option<Scan> {
        if self.starts("/>") {
            return Some(Scan::with(Kind::JsxSelfCloseEnd, 2, Action::Pop));
        }
        if self.starts("/*") {
            return self
                .until(2, "*/")
                .map(|len| Scan::new(Kind::MultiLineComment, len));
        }
        if self.starts("//") {
            let len = self.chars[self.pos..]
                .iter()
                .position(|&c| matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}'))
                .unwrap_or(self.chars.len() - self.pos);
            return Some(Scan::new(Kind::SingleLineComment, len));
        }
        None
    }

    fn tag_name(&self, kind: Kind) -> Option<Scan> {
        let len = self.jsx_name_len();
        (len > 0).then(|| Scan::new(kind, len))
    }

    pub(super) fn scan_jsx_child(&self) -> Scan {
        if self.starts("</") {
            return Scan::with(Kind::JsxClosingTagStart, 2, Action::Push(Mode::JsxCloseTag));
        }
        match self.ch(0) {
            Some('<') => Scan::with(Kind::JsxOpenLt, 1, Action::Push(Mode::JsxTag)),
            Some('{') => Scan::with(Kind::OpenBrace, 1, Action::JsxOpenBrace),
            _ => {
                let len = self.chars[self.pos..]
                    .iter()
                    .take_while(|&&c| c != '{' && c != '<')
                    .count();
                Scan::new(Kind::JsxText, len)
            }
        }
    }

    pub(super) fn scan_jsx_close(&self) -> Option<Scan> {
        let c = self.ch(0)?;
        match c {
            '>' => Some(Scan::with(Kind::JsxClosingTagEnd, 1, Action::PopPop)),
            '.' => Some(Scan::new(Kind::Dot, 1)),
            ':' => Some(Scan::new(Kind::Colon, 1)),
            c if is_tag_space(c) => Some(Scan::new(Kind::WhiteSpaces, self.tag_space_len())),
            _ => self.tag_name(Kind::JsxIdentifier),
        }
    }
}
