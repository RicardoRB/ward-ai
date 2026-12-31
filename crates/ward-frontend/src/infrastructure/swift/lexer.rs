//! The Swift lexer of `SwiftLexer.g4`: the longest match wins, and of two matches of one length the
//! rule declared first. Token kinds are ANTLR's display names: the quoted literal of a literal rule
//! (`'if'`, `'('`), the rule name otherwise (`Identifier`, `Decimal_literal`).

use std::collections::BTreeMap;
use std::sync::LazyLock;

/// `\xNN`: the backslash, the letter and the two digits of a byte escape.
const HEX_ESCAPE_LEN: usize = 4;
/// `\u{`: the characters before the digits of a braced unicode escape.
const UNICODE_ESCAPE_OPENING: usize = 3;

/// The literal rules `T__0` to `T__135`, which the grammar declares before every other rule.
const LITERALS: &[&str] = &[
    "#",
    "#available",
    "#colorLiteral",
    "#column",
    "#dsohandle",
    "#else",
    "#elseif",
    "#endif",
    "#file",
    "#fileLiteral",
    "#function",
    "#if",
    "#imageLiteral",
    "#keyPath",
    "#line",
    "#selector",
    "#sourceLocation",
    "Any",
    "Protocol",
    "Self",
    "Type",
    "\\",
    "`",
    "actor",
    "alpha",
    "arch",
    "arm",
    "arm64",
    "as",
    "assignment",
    "associatedtype",
    "associativity",
    "async",
    "await",
    "blue",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "convenience",
    "default",
    "defer",
    "deinit",
    "didSet",
    "do",
    "dynamic",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "file",
    "fileprivate",
    "final",
    "for",
    "func",
    "get",
    "green",
    "guard",
    "higherThan",
    "i386",
    "iOS",
    "iOSApplicationExtension",
    "if",
    "import",
    "in",
    "indirect",
    "infix",
    "init",
    "inout",
    "internal",
    "is",
    "lazy",
    "left",
    "let",
    "line",
    "lowerThan",
    "macOS",
    "macOSApplicationExtension",
    "mutating",
    "nil",
    "none",
    "nonmutating",
    "of",
    "open",
    "operator",
    "optional",
    "os",
    "override",
    "postfix",
    "precedence",
    "precedencegroup",
    "prefix",
    "private",
    "protocol",
    "public",
    "red",
    "repeat",
    "required",
    "resourceName",
    "rethrows",
    "return",
    "right",
    "safe",
    "self",
    "set",
    "static",
    "struct",
    "subscript",
    "super",
    "swift",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "tvOS",
    "type",
    "typealias",
    "unowned",
    "unowned(safe)",
    "unowned(unsafe)",
    "unsafe",
    "var",
    "watchOS",
    "weak",
    "where",
    "while",
    "willSet",
    "x86_64",
    "#fileID",
    "#filePath",
    "#unavailable",
];

const CONTEXTUAL: &[&str] = &[
    "any",
    "some",
    "borrowing",
    "consuming",
    "sending",
    "isolated",
    "each",
    "consume",
    "macro",
    "package",
    "nonisolated",
];

const PLATFORMS: &[&str] = &[
    "iOS",
    "macOS",
    "OSX",
    "watchOS",
    "tvOS",
    "visionOS",
    "macCatalyst",
];

/// The literals by their first character, each list in the order of the rules.
static LITERALS_BY_START: LazyLock<BTreeMap<char, Vec<&str>>> = LazyLock::new(|| {
    let mut by_start: BTreeMap<char, Vec<&str>> = BTreeMap::new();
    for literal in LITERALS {
        by_start.entry(literal.chars().next().unwrap_or_default()).or_default().push(literal);
    }
    by_start
});

/// The single-character punctuation rules, `DOT` to `TILDE`.
const PUNCTUATION: &str = ".{([})],:;<>_!?@&-=|/+*%^~";

/// The channel a token is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Channel {
    Default,
    /// Whitespace.
    Space,
    /// A block or line comment.
    Comment,
}

/// One token: its display name, its code-point range (stop inclusive) and where it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) kind: String,
    pub(crate) text: String,
    pub(crate) start: usize,
    pub(crate) stop: usize,
    pub(crate) line: usize,
    /// 0-based code-point column.
    pub(crate) column: usize,
    pub(crate) channel: Channel,
}

/// A character no rule matches, as `WardLexerBase` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LexError {
    pub(crate) line: usize,
    /// 1-based column.
    pub(crate) column: usize,
    pub(crate) text: String,
}

/// Every token of `source`, the hidden ones included, and the lexer errors.
pub(crate) fn lex(source: &str) -> (Vec<Token>, Vec<LexError>) {
    let chars: Vec<char> = source.chars().collect();
    let mut lexer = Lexer {
        chars: &chars,
        line: 1,
        column: 0,
    };
    let mut tokens = Vec::new();
    let mut errors = Vec::new();
    // a byte order mark is no text of the first line: it is no token and takes no column
    let mut i = usize::from(chars.first() == Some(&'\u{feff}'));
    while i < chars.len() {
        match lexer.longest(i) {
            Some((len, kind, channel)) => {
                tokens.push(Token {
                    kind,
                    text: chars[i..i + len].iter().collect(),
                    start: i,
                    stop: i + len - 1,
                    line: lexer.line,
                    column: lexer.column,
                    channel,
                });
                lexer.advance(i, len);
                i += len;
            }
            None => {
                errors.push(LexError {
                    line: lexer.line,
                    column: lexer.column + 1,
                    text: format!("token recognition error at: '{}'", chars[i]),
                });
                lexer.advance(i, 1);
                i += 1;
            }
        }
    }
    (tokens, errors)
}

struct Lexer<'c> {
    chars: &'c [char],
    line: usize,
    column: usize,
}

// The cursor and block comments.
impl Lexer<'_> {
    fn advance(&mut self, from: usize, len: usize) {
        for &c in &self.chars[from..from + len] {
            if c == '\n' {
                self.line += 1;
                self.column = 0;
            } else {
                self.column += 1;
            }
        }
    }

    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn starts(&self, i: usize, text: &str) -> bool {
        (i..).zip(text.chars()).all(|(j, c)| self.at(j) == Some(c))
    }

    /// The longest match at `i`: its length, kind and channel; the first rule wins a tie.
    fn longest(&self, i: usize) -> Option<(usize, String, Channel)> {
        let mut best: Option<(usize, String, Channel)> = None;
        let mut offer = |len: usize, kind: &dyn Fn() -> String, channel: Channel| {
            if len > 0 && best.as_ref().is_none_or(|(b, _, _)| len > *b) {
                best = Some((len, kind(), channel));
            }
        };
        for literal in self.at(i).and_then(|c| LITERALS_BY_START.get(&c)).into_iter().flatten() {
            if self.starts(i, literal) {
                offer(literal.chars().count(), &|| format!("'{literal}'"), Channel::Default);
            }
        }
        offer(
            self.platform(i),
            &|| "Platform_name_platform_version".into(),
            Channel::Default,
        );
        offer(
            self.contextual(i),
            &|| "Contextual_keyword".into(),
            Channel::Default,
        );
        offer(self.identifier(i), &|| "Identifier".into(), Channel::Default);
        if let Some(c) = self.at(i).filter(|c| PUNCTUATION.contains(*c)) {
            offer(1, &|| format!("'{c}'"), Channel::Default);
        }
        if self.at(i).is_some_and(operator_head_other) {
            offer(1, &|| "Operator_head_other".into(), Channel::Default);
        }
        if self.at(i).is_some_and(operator_following) {
            offer(
                1,
                &|| "Operator_following_character".into(),
                Channel::Default,
            );
        }
        self.numbers(i, &mut offer);
        offer(
            self.multiline_string(i),
            &|| "Multiline_string_literal".into(),
            Channel::Default,
        );
        offer(
            self.static_string(i),
            &|| "Static_string_literal".into(),
            Channel::Default,
        );
        offer(
            self.interpolated_string(i).map_or(0, |end| end - i),
            &|| "Interpolated_string_literal".into(),
            Channel::Default,
        );
        offer(
            self.count_while(i, is_space),
            &|| "WS".into(),
            Channel::Space,
        );
        offer(
            self.block_comment(i).map_or(0, |end| end - i),
            &|| "Block_comment".into(),
            Channel::Comment,
        );
        if self.starts(i, "//") || self.starts_interpreter_line(i) {
            offer(
                2 + self.count_while(i + 2, |c| c != '\n' && c != '\r'),
                &|| "Line_comment".into(),
                Channel::Comment,
            );
        }
        best
    }

    /// A `#!` first line, after a byte order mark at most; it is read as a comment.
    fn starts_interpreter_line(&self, i: usize) -> bool {
        (i == 0 || (i == 1 && self.at(0) == Some('\u{feff}'))) && self.starts(i, "#!")
    }

    fn count_while(&self, i: usize, test: impl Fn(char) -> bool) -> usize {
        self.chars[i.min(self.chars.len())..]
            .iter()
            .take_while(|c| test(**c))
            .count()
    }

    /// The end of a nested block comment at `i`.
    fn block_comment(&self, i: usize) -> Option<usize> {
        if !self.starts(i, "/*") {
            return None;
        }
        let mut j = i + 2;
        loop {
            if j >= self.chars.len() {
                return None;
            }
            if self.starts(j, "*/") {
                return Some(j + 2);
            }
            if self.starts(j, "/*")
                && let Some(end) = self.block_comment(j)
            {
                j = end;
                continue;
            }
            j += 1;
        }
    }
}

// Names and platform conditions.
impl Lexer<'_> {
    fn platform(&self, i: usize) -> usize {
        let mut name = 0;
        for platform in PLATFORMS {
            if self.starts(i, platform) {
                let len = platform.len();
                let extended = if self.starts(i + len, "ApplicationExtension") {
                    len + "ApplicationExtension".len()
                } else {
                    len
                };
                name = name.max(extended);
            }
        }
        if self.starts(i, "DriverKit") {
            name = name.max("DriverKit".len());
        }
        if name == 0 {
            return 0;
        }
        let space = self.count_while(i + name, is_space);
        if space == 0 {
            return 0;
        }
        let version = self.version(i + name + space);
        if version == 0 {
            0
        } else {
            name + space + version
        }
    }

    /// `digits ('.' digits ('.' digits)?)?`, longest.
    fn version(&self, i: usize) -> usize {
        let digits = |at: usize| self.count_while(at, |c| c.is_ascii_digit());
        let first = digits(i);
        if first == 0 {
            return 0;
        }
        let mut len = first;
        for _ in 0..2 {
            if self.at(i + len) != Some('.') {
                break;
            }
            let next = digits(i + len + 1);
            if next == 0 {
                break;
            }
            len += 1 + next;
        }
        len
    }

    fn contextual(&self, i: usize) -> usize {
        CONTEXTUAL
            .iter()
            .filter(|word| self.starts(i, word) && self.before_name(i + word.len()))
            .map(|word| word.len())
            .max()
            .unwrap_or(0)
    }

    /// `SwiftContextualKeywords.isBeforeName`, with `at` the character after the keyword.
    fn before_name(&self, at: usize) -> bool {
        let spaces = self.count_while(at, |c| c == ' ' || c == '\t');
        let next = self.at(at + spaces);
        let name_start = next.is_some_and(|c| c.is_alphabetic() || c == '_' || c == '`');
        let open = matches!(next, Some('(' | '[' | '@'));
        (spaces > 0 && (name_start || open)) || (next == Some('(') && spaces == 0)
    }

    fn identifier(&self, i: usize) -> usize {
        let rest = |at: usize| self.count_while(at, identifier_character);
        match self.at(i) {
            Some(c) if identifier_head(c) => 1 + rest(i + 1),
            // `` `$` `` names the `$` prefix in a macro role: `names: prefixed(`$`)`
            Some('`') if self.at(i + 1).is_some_and(|c| identifier_head(c) || c == '$') => {
                let len = 2 + rest(i + 2);
                if self.at(i + len) == Some('`') {
                    len + 1
                } else {
                    0
                }
            }
            Some('$') => {
                let digits = self.count_while(i + 1, |c| c.is_ascii_digit());
                let named = if self.at(i + 1).is_some_and(identifier_head) {
                    2 + rest(i + 2)
                } else {
                    0
                };
                if digits > 0 {
                    named.max(1 + digits)
                } else {
                    named
                }
            }
            _ => 0,
        }
    }
}

// Numbers.
impl Lexer<'_> {
    fn numbers(&self, i: usize, offer: &mut impl FnMut(usize, &dyn Fn() -> String, Channel)) {
        let prefixed = |prefix: &str, digit: fn(char) -> bool| {
            if self.starts(i, prefix) && self.at(i + prefix.len()).is_some_and(digit) {
                prefix.len() + self.count_while(i + prefix.len(), |c| digit(c) || c == '_')
            } else {
                0
            }
        };
        let decimal = self.decimal(i);
        offer(
            prefixed("0b", |c| c == '0' || c == '1'),
            &|| "Binary_literal".into(),
            Channel::Default,
        );
        offer(
            prefixed("0o", |c| ('0'..='7').contains(&c)),
            &|| "Octal_literal".into(),
            Channel::Default,
        );
        offer(decimal, &|| "Decimal_literal".into(), Channel::Default);
        let hex = prefixed("0x", |c| c.is_ascii_hexdigit());
        offer(hex, &|| "Hexadecimal_literal".into(), Channel::Default);
        offer(
            self.floating(i, decimal, hex),
            &|| "Floating_point_literal".into(),
            Channel::Default,
        );
    }

    fn decimal(&self, i: usize) -> usize {
        if self.at(i).is_some_and(|c| c.is_ascii_digit()) {
            1 + self.count_while(i + 1, |c| c.is_ascii_digit() || c == '_')
        } else {
            0
        }
    }

    fn floating(&self, i: usize, decimal: usize, hex: usize) -> usize {
        let mut best = 0;
        let after_member_dot = i >= 1
            && self.at(i - 1) == Some('.')
            && (i < 2 || self.at(i - 2) != Some('.'));
        if decimal > 0 && !after_member_dot {
            let mut len = decimal;
            if self.at(i + len) == Some('.') {
                let fraction = self.decimal(i + len + 1);
                if fraction > 0 {
                    len += 1 + fraction;
                }
            }
            len += self.exponent(i + len, ['e', 'E']);
            best = len;
        }
        if hex > 0 {
            let mut len = hex;
            if self.at(i + len) == Some('.') && self.at(i + len + 1).is_some_and(|c| c.is_ascii_hexdigit()) {
                len += 2 + self.count_while(i + len + 2, |c| c.is_ascii_hexdigit() || c == '_');
            }
            let exponent = self.exponent(i + len, ['p', 'P']);
            if exponent > 0 {
                best = best.max(len + exponent);
            }
        }
        best
    }

    /// `[eE] [+-]? Decimal_literal`, or 0.
    fn exponent(&self, at: usize, marks: [char; 2]) -> usize {
        if !self.at(at).is_some_and(|c| marks.contains(&c)) {
            return 0;
        }
        let sign = usize::from(matches!(self.at(at + 1), Some('+' | '-')));
        let digits = self.decimal(at + 1 + sign);
        if digits == 0 { 0 } else { 1 + sign + digits }
    }
}

// String literals.
impl Lexer<'_> {
    fn multiline_string(&self, i: usize) -> usize {
        ["\"\"\"", "#\"\"\"", "##\"\"\""]
            .iter()
            .filter(|open| self.starts(i, open))
            .filter_map(|open| {
                let hashes = open.matches('#').count();
                let close = format!("\"\"\"{}", "#".repeat(hashes));
                self.multiline_end(i + open.len(), &close, hashes)
                    .map(|end| end + close.len() - i)
            })
            .max()
            .unwrap_or(0)
    }

    /// The index of the closing delimiter of a multiline string, skipping its interpolations (which
    /// may hold strings of their own).
    fn multiline_end(&self, from: usize, close: &str, hashes: usize) -> Option<usize> {
        let interpolation = format!("\\{}(", "#".repeat(hashes));
        let mut j = from;
        while j < self.chars.len() {
            if self.starts(j, close) {
                return Some(j);
            }
            if self.starts(j, &interpolation) {
                j = self.interpolation_end(j + interpolation.chars().count())?;
            } else {
                j += 1;
            }
        }
        None
    }

    /// The index after the `)` that closes an interpolation whose `(` ends just before `from`.
    fn interpolation_end(&self, from: usize) -> Option<usize> {
        let (mut j, mut depth) = (from, 1_usize);
        while j < self.chars.len() {
            let nested = self.multiline_string(j).max(self.static_string(j));
            if nested > 0 {
                j += nested;
                continue;
            }
            match self.chars[j] {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            j += 1;
            if depth == 0 {
                return Some(j);
            }
        }
        None
    }

    /// The index of the first `close` at or after `from`; a line break stops the search when
    /// `single_line` is set.
    fn find(&self, from: usize, close: &str, single_line: bool) -> Option<usize> {
        let mut j = from;
        while j < self.chars.len() {
            if self.starts(j, close) {
                return Some(j);
            }
            if single_line && matches!(self.chars[j], '\n' | '\r') {
                return None;
            }
            j += 1;
        }
        None
    }

    fn static_string(&self, i: usize) -> usize {
        for (open, close) in [("#\"", "\"#"), ("##\"", "\"##"), ("#/", "/#")] {
            if self.starts(i, open)
                && let Some(end) = self.find(i + open.len(), close, true)
            {
                return end + close.len() - i;
            }
        }
        if self.at(i) != Some('"') {
            return 0;
        }
        let mut j = i + 1;
        loop {
            match self.at(j) {
                Some('"') => return j + 1 - i,
                Some('\\') => match self.escape(j) {
                    Some(len) => j += len,
                    None => return 0,
                },
                Some('\n' | '\r') | None => return 0,
                Some(_) => j += 1,
            }
        }
    }

    /// The length of the `Escaped_character` at `j`.
    fn escape(&self, j: usize) -> Option<usize> {
        match self.at(j + 1)? {
            '0' | '\\' | 't' | 'n' | 'r' | '"' | '\'' => Some(2),
            'x' if self.at(j + 2).is_some_and(|c| c.is_ascii_hexdigit())
                && self.at(j + HEX_ESCAPE_LEN - 1).is_some_and(|c| c.is_ascii_hexdigit()) =>
            {
                Some(HEX_ESCAPE_LEN)
            }
            'u' if self.at(j + 2) == Some('{') => {
                let digits = self.count_while(j + UNICODE_ESCAPE_OPENING, |c| c.is_ascii_hexdigit());
                (digits > 0 && self.at(j + UNICODE_ESCAPE_OPENING + digits) == Some('}')).then_some(UNICODE_ESCAPE_OPENING + 1 + digits)
            }
            _ => None,
        }
    }

    /// The end (exclusive) of the `Interpolated_string_literal` at `i`.
    fn interpolated_string(&self, i: usize) -> Option<usize> {
        if self.at(i) != Some('"') {
            return None;
        }
        let mut j = i + 1;
        loop {
            match self.at(j)? {
                '"' => return Some(j + 1),
                '\\' => j = self.interpolated_escape(j)?,
                '\n' | '\r' => return None,
                _ => j += 1,
            }
        }
    }

    /// After the backslash at `j`: an escape, a key-path backslash, or an interpolation.
    fn interpolated_escape(&self, j: usize) -> Option<usize> {
        if let Some(len) = self.escape(j) {
            return Some(j + len);
        }
        match self.at(j + 1)? {
            '.' | 'A'..='Z' => Some(j + 2),
            '(' => self.interpolation(j + 2),
            _ => None,
        }
    }

    /// The end of an interpolation whose body starts at `from`: parentheses nest, a quote opens a
    /// nested string.
    fn interpolation(&self, from: usize) -> Option<usize> {
        let mut depth = 0_usize;
        let mut j = from;
        let mut empty = true;
        loop {
            match self.at(j)? {
                '"' => {
                    j = self.interpolated_string(j)?;
                    empty = false;
                    continue;
                }
                '\\' => {
                    j = self.interpolated_escape(j)?;
                    empty = false;
                    continue;
                }
                '\n' | '\r' => return None,
                '(' => depth += 1,
                ')' if depth == 0 => return (!empty).then_some(j + 1),
                ')' => depth -= 1,
                _ => {}
            }
            empty = false;
            j += 1;
        }
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t' | '\u{000B}' | '\u{000C}' | '\u{0000}')
}

fn identifier_head(c: char) -> bool {
    let u = u32::from(c);
    c.is_ascii_alphabetic()
        || c == '_'
        || matches!(
            u,
            0xA8 | 0xAA | 0xAD | 0xAF | 0xB2..=0xB5 | 0xB7..=0xBA | 0xBC..=0xBE | 0xC0..=0xD6
                | 0xD8..=0xF6 | 0xF8..=0xFF | 0x100..=0x2FF | 0x370..=0x167F | 0x1681..=0x180D
                | 0x180F..=0x1DBF | 0x1E00..=0x1FFF | 0x200B..=0x200D | 0x202A..=0x202E
                | 0x203F..=0x2040 | 0x2054 | 0x2060..=0x206F | 0x2070..=0x20CF | 0x2100..=0x218F
                | 0x2460..=0x24FF | 0x2776..=0x2793 | 0x2C00..=0x2DFF | 0x2E80..=0x2FFF
                | 0x3004..=0x3007 | 0x3021..=0x302F | 0x3031..=0x303F | 0x3040..=0xD7FF
                | 0xF900..=0xFD3D | 0xFD40..=0xFDCF | 0xFDF0..=0xFE1F | 0xFE30..=0xFE44
                | 0xFE47..=0xFFFD
        )
}

/// Swift accepts `$` after the first character of a name, as macros write `_$id`.
fn identifier_character(c: char) -> bool {
    c.is_ascii_digit()
        || c == '$'
        || matches!(
            u32::from(c),
            0x300..=0x36F | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F
        )
        || identifier_head(c)
}

fn operator_head_other(c: char) -> bool {
    matches!(
        u32::from(c),
        0xA1..=0xA7 | 0xA9 | 0xAB | 0xAC | 0xAE | 0xB0..=0xB1 | 0xB6 | 0xBB | 0xBF | 0xD7 | 0xF7
            | 0x2016..=0x2017 | 0x2020..=0x2027 | 0x2030..=0x203E | 0x2041..=0x2053
            | 0x2055..=0x205E | 0x2190..=0x23FF | 0x2500..=0x2775 | 0x2794..=0x2BFF
            | 0x2E00..=0x2E7F | 0x3001..=0x3003 | 0x3008..=0x3030
    )
}

fn operator_following(c: char) -> bool {
    matches!(
        u32::from(c),
        0x300..=0x36F | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<String> {
        lex(source)
            .0
            .into_iter()
            .filter(|t| t.channel == Channel::Default)
            .map(|t| format!("{}={}", t.kind, t.text))
            .collect()
    }

    #[test]
    fn keywords_identifiers_and_split_operators() {
        assert_eq!(
            kinds("func f() -> Int"),
            ["'func'=func", "Identifier=f", "'('=(", "')'=)", "'-'=-", "'>'=>", "Identifier=Int"]
        );
    }

    #[test]
    fn numbers_strings_and_platforms() {
        assert_eq!(kinds("1.5 t.0.1 0x1p3 1_000"), [
            "Floating_point_literal=1.5",
            "Identifier=t",
            "'.'=.",
            "Decimal_literal=0",
            "'.'=.",
            "Decimal_literal=1",
            "Floating_point_literal=0x1p3",
            "Decimal_literal=1_000"
        ]);
        assert_eq!(kinds(r#""a" "\(b)" "#), [
            "Static_string_literal=\"a\"",
            "Interpolated_string_literal=\"\\(b)\""
        ]);
        assert_eq!(kinds("iOS 13.0, *"), [
            "Platform_name_platform_version=iOS 13.0",
            "','=,",
            "'*'=*"
        ]);
    }

    #[test]
    fn contextual_keywords_need_a_name_after_them() {
        assert_eq!(kinds("some View"), ["Contextual_keyword=some", "Identifier=View"]);
        assert_eq!(kinds("some = 1"), ["Identifier=some", "'='==", "Decimal_literal=1"]);
    }

    #[test]
    fn nested_comments_and_errors() {
        let (tokens, errors) = lex("/* a /* b */ c */ \u{1F600}");
        assert_eq!(tokens[0].kind, "Block_comment");
        assert_eq!(errors.len(), 1);
        assert_eq!((errors[0].line, errors[0].column), (1, 19));
    }
}
