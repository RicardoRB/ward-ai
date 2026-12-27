//! The default mode of the Flow lexer: punctuators, words, literals, comments and whitespace.

use super::kind::{Kind, word_kind};
use super::lexer::{Action, Lexer, Mode, Scan};
use super::lexer_literals::{identifier_len, number, regex_len, string_len};

/// What opens an HTML-like comment, a CDATA section and a `<<=` operator.
const HTML_COMMENT_OPEN: &str = "<!--";
const CDATA_OPEN: &str = "<![CDATA[";
const LEFT_SHIFT_ASSIGN: &str = "<<=";

/// The punctuators of the default mode, longest first, so the first match is the longest one.
/// `/`, `<`, `{`, `}`, `#` and `` ` `` have rules of their own.
const PUNCTUATORS: &[(&str, Kind)] = &[
    (">>>=", Kind::RightShiftLogicalAssign),
    ("...", Kind::Ellipsis),
    ("===", Kind::IdentityEquals),
    ("!==", Kind::IdentityNotEquals),
    ("**=", Kind::PowerAssign),
    ("??=", Kind::NullishCoalescingAssign),
    ("||=", Kind::LogicalOrAssign),
    ("&&=", Kind::LogicalAndAssign),
    (">>>", Kind::RightShiftLogical),
    (">>=", Kind::RightShiftArithmeticAssign),
    ("?.", Kind::QuestionMarkDot),
    ("++", Kind::PlusPlus),
    ("--", Kind::MinusMinus),
    ("**", Kind::Power),
    ("??", Kind::NullCoalesce),
    (">>", Kind::RightShiftArithmetic),
    (">=", Kind::GreaterThanEquals),
    ("==", Kind::Equals),
    ("!=", Kind::NotEquals),
    ("&&", Kind::And),
    ("||", Kind::Or),
    ("*=", Kind::MultiplyAssign),
    ("%=", Kind::ModulusAssign),
    ("+=", Kind::PlusAssign),
    ("-=", Kind::MinusAssign),
    ("&=", Kind::BitAndAssign),
    ("^=", Kind::BitXorAssign),
    ("|=", Kind::BitOrAssign),
    ("=>", Kind::Arrow),
    ("[", Kind::OpenBracket),
    ("]", Kind::CloseBracket),
    ("(", Kind::OpenParen),
    (")", Kind::CloseParen),
    (";", Kind::SemiColon),
    (",", Kind::Comma),
    ("=", Kind::Assign),
    ("?", Kind::QuestionMark),
    (":", Kind::Colon),
    (".", Kind::Dot),
    ("+", Kind::Plus),
    ("-", Kind::Minus),
    ("~", Kind::BitNot),
    ("!", Kind::Not),
    ("*", Kind::Multiply),
    ("%", Kind::Modulus),
    ("@", Kind::At),
    (">", Kind::MoreThan),
    ("&", Kind::BitAnd),
    ("^", Kind::BitXOr),
    ("|", Kind::BitOr),
];

/// Token types after which a slash divides, so no regular expression can follow.
const NO_REGEX_AFTER: &[Kind] = &[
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
];

/// `WhiteSpaces` of the grammar.
fn is_white(c: char) -> bool {
    matches!(c, '\t' | '\u{b}' | '\u{c}' | ' ' | '\u{a0}')
}

/// `LineTerminator` of the grammar.
pub(in crate::infrastructure::typescript) fn is_line_terminator(c: char) -> bool {
    matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}')
}

// Scanning tokens.
impl Lexer<'_> {
    pub(super) fn scan_default(&self) -> Scan {
        let Some(c) = self.ch(0) else {
            return Scan::new(Kind::UnexpectedCharacter, 1);
        };
        match c {
            '/' => self.slash(),
            '<' => self.less_than(),
            '#' => self.hash(),
            '`' => Scan::with(Kind::BackTick, 1, Action::Push(Mode::Template)),
            '{' => Scan::with(Kind::OpenBrace, 1, Action::OpenBrace),
            '}' => self.closing_brace(),
            '"' | '\'' => self.string(),
            '0'..='9' => self.number(),
            '.' if self.ch(1).is_some_and(|d| d.is_ascii_digit()) => self.number(),
            c if is_white(c) => self.white(),
            c if is_line_terminator(c) => Scan::new(Kind::LineTerminator, 1),
            _ => self.word_or_punctuator(),
        }
    }

    fn rest(&self) -> &[char] {
        &self.chars[self.pos..]
    }

    fn regex_possible(&self) -> bool {
        self.last.is_none_or(|kind| !NO_REGEX_AFTER.contains(&kind))
    }

    fn slash(&self) -> Scan {
        if self.starts("/*") {
            if let Some(len) = self.until(2, "*/") {
                return Scan::new(Kind::MultiLineComment, len);
            }
        } else if self.starts("//") {
            return Scan::new(Kind::SingleLineComment, self.line_len());
        } else if self.regex_possible()
            && let Some(len) = regex_len(self.rest())
        {
            return Scan::new(Kind::RegularExpressionLiteral, len);
        }
        if self.starts("/=") {
            Scan::new(Kind::DivideAssign, 2)
        } else {
            Scan::new(Kind::Divide, 1)
        }
    }

    /// The length through the first `close` at or after `from`, as `.*?` matches it.
    pub(super) fn until(&self, from: usize, close: &str) -> Option<usize> {
        let close: Vec<char> = close.chars().collect();
        let rest = self.rest();
        (from..rest.len())
            .find(|&i| rest[i..].starts_with(&close))
            .map(|i| i + close.len())
    }

    /// The length up to the next line terminator.
    pub(super) fn line_len(&self) -> usize {
        self.rest()
            .iter()
            .position(|&c| is_line_terminator(c))
            .unwrap_or(self.rest().len())
    }

    fn less_than(&self) -> Scan {
        if self.starts(HTML_COMMENT_OPEN)
            && let Some(len) = self.until(HTML_COMMENT_OPEN.len(), "-->")
        {
            return Scan::new(Kind::HtmlComment, len);
        }
        if self.starts(CDATA_OPEN)
            && let Some(len) = self.until(CDATA_OPEN.len(), "]]>")
        {
            return Scan::new(Kind::CDataComment, len);
        }
        if self.starts(LEFT_SHIFT_ASSIGN) {
            return Scan::new(Kind::LeftShiftArithmeticAssign, LEFT_SHIFT_ASSIGN.len());
        }
        if self.starts("<<") {
            return Scan::new(Kind::LeftShiftArithmetic, 2);
        }
        if self.starts("<=") {
            return Scan::new(Kind::LessThanEquals, 2);
        }
        if self.is_jsx_start() {
            return Scan::with(Kind::JsxOpenLt, 1, Action::Push(Mode::JsxTag));
        }
        Scan::new(Kind::LessThan, 1)
    }
}

// Words, numbers and punctuation.
impl Lexer<'_> {
    fn hash(&self) -> Scan {
        if self.last.is_none() && self.ch(1) == Some('!') {
            Scan::new(Kind::HashBangLine, self.line_len())
        } else {
            Scan::new(Kind::Hashtag, 1)
        }
    }

    fn closing_brace(&self) -> Scan {
        if self.in_template() {
            Scan::with(Kind::TemplateCloseBrace, 1, Action::TemplateClose)
        } else {
            Scan::with(Kind::CloseBrace, 1, Action::CloseBrace)
        }
    }

    fn string(&self) -> Scan {
        match string_len(self.rest()) {
            Some(len) => Scan::with(Kind::StringLiteral, len, Action::StringLiteral),
            None => Scan::new(Kind::UnexpectedCharacter, 1),
        }
    }

    fn number(&self) -> Scan {
        let (kind, len) = number(self.rest(), self.strict());
        Scan::new(kind, len)
    }

    fn white(&self) -> Scan {
        let len = self.rest().iter().take_while(|&&c| is_white(c)).count();
        Scan::new(Kind::WhiteSpaces, len)
    }

    fn word_or_punctuator(&self) -> Scan {
        let len = identifier_len(self.rest());
        if len > 0 {
            return self.word(len);
        }
        PUNCTUATORS
            .iter()
            .find(|(text, _)| self.starts(text))
            .map_or(Scan::new(Kind::UnexpectedCharacter, 1), |&(text, kind)| {
                Scan::new(kind, text.chars().count())
            })
    }

    fn word(&self, len: usize) -> Scan {
        let text: String = self.rest()[..len].iter().collect();
        if text == "yield" && self.ch(len) == Some('*') {
            return Scan::new(Kind::YieldStar, len + 1);
        }
        Scan::new(word_kind(&text, self.strict()), len)
    }
}
