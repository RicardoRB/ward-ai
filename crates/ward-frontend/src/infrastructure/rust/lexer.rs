//! The token stream of `RustLexer.g4`: the shape pass takes every leaf from here, so the tokens
//! are those of 0.12.x even where tree-sitter-rust splits or joins them differently.

/// The path root `$crate` of a macro.
const DOLLAR_CRATE: &str = "$crate";
/// `\xNN`: the backslash, the letter and the two digits of a byte escape.
const HEX_ESCAPE_LEN: usize = 4;
/// The `f32` or `f64` that ends a float literal.
const FLOAT_SUFFIX_LEN: usize = 3;

/// One token on the default channel: its ANTLR kind and its byte range.
#[derive(Clone, Debug)]
pub(super) struct Lexeme {
    pub(super) kind: String,
    pub(super) start: usize,
    pub(super) end: usize,
}

/// The tokens and the byte ranges of the comments of `text`.
pub(super) struct Lexed {
    pub(super) tokens: Vec<Lexeme>,
    pub(super) comments: Vec<(usize, usize)>,
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final",
    "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "union",
    "macro_rules",
];

/// Kinds after which a `.` keeps a number from being a float (`t.0.1`), as `RustLexerBase` has.
const BLOCKS_FLOAT: &[&str] = &[
    "CHAR_LITERAL",
    "STRING_LITERAL",
    "RAW_STRING_LITERAL",
    "BYTE_LITERAL",
    "BYTE_STRING_LITERAL",
    "RAW_BYTE_STRING_LITERAL",
    "INTEGER_LITERAL",
    "'super'",
    "'self'",
    "'Self'",
    "'crate'",
    "'$crate'",
    "'>'",
    "'}'",
    "']'",
    "')'",
    "'await'",
    "NON_KEYWORD_IDENTIFIER",
    "RAW_IDENTIFIER",
    "'macro_rules'",
];

pub(super) const PUNCTUATION: &[&str] = &[
    "...", "..=", "<<=", ">>=", "..", "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=",
    "-=", "*=", "/=", "%=", "^=", "&=", "|=", "+", "-", "*", "/", "%", "^", "!", "&", "|", "=",
    "<", ">", "@", ".", ",", ";", ":", "#", "$", "?", "{", "}", "[", "]", "(", ")",
];

fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\r'
            | '\u{b}'
            | '\u{c}'
            | '\u{85}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'
            | '\u{2029}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

fn ident_start(c: char) -> bool {
    c.is_alphabetic()
}

fn ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\u{b7}'
}

struct Lexer<'a> {
    text: &'a str,
    pos: usize,
    out: Lexed,
}

/// Splits `text` into the tokens and comments of the ANTLR lexer.
pub(super) fn lex(text: &str) -> Lexed {
    let mut lexer = Lexer {
        text,
        pos: 0,
        out: Lexed {
            tokens: Vec::new(),
            comments: Vec::new(),
        },
    };
    lexer.run();
    lexer.out
}

// Reading text.
impl Lexer<'_> {
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    fn peek(&self, n: usize) -> Option<char> {
        self.rest().chars().nth(n)
    }

    fn push(&mut self, kind: &str, len: usize) {
        self.out.tokens.push(Lexeme {
            kind: kind.to_string(),
            start: self.pos,
            end: self.pos + len,
        });
        self.pos += len;
    }

    fn run(&mut self) {
        self.shebang();
        while let Some(c) = self.peek(0) {
            if is_space(c) {
                self.pos += c.len_utf8();
            } else if !self.comment() && !self.literal() && !self.word() {
                self.punctuation(c);
            }
        }
    }

    fn shebang(&mut self) {
        let body = self.rest().strip_prefix('\u{feff}').unwrap_or(self.rest());
        if body.starts_with("#!") && !body[2..].starts_with('[') {
            let end = self.rest().find(['\r', '\n']).unwrap_or(self.rest().len());
            self.out.comments.push((self.pos, self.pos + end));
            self.pos += end;
        }
    }

    fn comment(&mut self) -> bool {
        let rest = self.rest();
        let len = if rest.starts_with("//") {
            rest.find(['\r', '\n']).unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            block_comment(rest)
        } else {
            return false;
        };
        self.out.comments.push((self.pos, self.pos + len));
        self.pos += len;
        true
    }
}

// Literals, words and punctuation.
impl Lexer<'_> {
    fn literal(&mut self) -> bool {
        let rest = self.rest();
        let prefixed = [
            ("br", "RAW_BYTE_STRING_LITERAL"),
            ("cr", "RAW_C_STRING_LITERAL"),
            ("r", "RAW_STRING_LITERAL"),
        ];
        for (prefix, kind) in prefixed {
            if let Some(len) = rest.strip_prefix(prefix).and_then(raw_string) {
                self.push(kind, prefix.len() + len);
                return true;
            }
        }
        let quoted = [
            ("b\"", "BYTE_STRING_LITERAL"),
            ("c\"", "C_STRING_LITERAL"),
            ("\"", "STRING_LITERAL"),
        ];
        for (prefix, kind) in quoted {
            if let Some(body) = rest.strip_prefix(prefix) {
                let len = prefix.len() + string_body(body);
                self.push(kind, len);
                return true;
            }
        }
        if let Some(len) = rest.strip_prefix("b'").and_then(char_body) {
            self.push("BYTE_LITERAL", 2 + len);
            return true;
        }
        if rest.starts_with('\'') {
            return self.quote();
        }
        if rest.starts_with(|c: char| c.is_ascii_digit()) {
            self.number();
            return true;
        }
        false
    }

    fn quote(&mut self) -> bool {
        let rest = self.rest();
        if let Some(len) = char_body(&rest[1..]) {
            self.push("CHAR_LITERAL", 1 + len);
            return true;
        }
        let name = ident_len(&rest[1..]);
        match &rest[1..1 + name] {
            "static" => self.push("''static'", "'static".len()),
            "" if rest[1..].starts_with('_') => self.push("''_'", 2),
            "" => return false,
            _ => self.push("LIFETIME_OR_LABEL", 1 + name),
        }
        true
    }

    fn number(&mut self) {
        let rest = self.rest();
        let integer = integer_len(rest);
        let float = if self.float_possible() {
            float_len(rest)
        } else {
            0
        };
        if float > integer {
            self.push("FLOAT_LITERAL", float);
        } else {
            self.push("INTEGER_LITERAL", integer);
        }
    }

    fn float_possible(&self) -> bool {
        let tokens = &self.out.tokens;
        let n = tokens.len();
        if n < 2 || tokens[n - 1].kind != "'.'" {
            return true;
        }
        !BLOCKS_FLOAT.contains(&tokens[n - 2].kind.as_str())
    }

    fn word(&mut self) -> bool {
        let rest = self.rest();
        if rest.starts_with(DOLLAR_CRATE) && !rest[DOLLAR_CRATE.len()..].starts_with(ident_continue) {
            self.push("'$crate'", DOLLAR_CRATE.len());
            return true;
        }
        if let Some(raw) = rest.strip_prefix("r#") {
            let len = ident_len(raw);
            if len > 0 {
                self.push("RAW_IDENTIFIER", 2 + len);
                return true;
            }
        }
        let len = ident_len(rest);
        if len == 0 {
            return false;
        }
        let word = &rest[..len];
        if KEYWORDS.contains(&word) {
            self.push(&format!("'{word}'"), len);
        } else {
            self.push("NON_KEYWORD_IDENTIFIER", len);
        }
        true
    }

    fn punctuation(&mut self, c: char) {
        let rest = self.rest();
        match PUNCTUATION.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => {
                let kind = format!("'{p}'");
                self.push(&kind, p.len());
            }
            None if c == '_' => self.push("'_'", 1),
            // A character no token takes: tree-sitter accepted the file, so skip it.
            None => self.pos += c.len_utf8(),
        }
    }
}

/// The length of an identifier at the start of `text`, or 0.
fn ident_len(text: &str) -> usize {
    let mut chars = text.char_indices();
    match chars.next() {
        Some((_, c)) if ident_start(c) => {}
        Some((_, '_')) => {
            let rest = &text[1..];
            let more = rest
                .char_indices()
                .find(|&(_, c)| !ident_continue(c))
                .map_or(rest.len(), |(i, _)| i);
            return if more == 0 { 0 } else { 1 + more };
        }
        _ => return 0,
    }
    text.char_indices()
        .skip(1)
        .find(|&(_, c)| !ident_continue(c))
        .map_or(text.len(), |(i, _)| i)
}

fn block_comment(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut depth = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
        } else if bytes[i..].starts_with(b"*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += 1;
        }
    }
    text.len()
}

/// The length of `#*"…"#*` at the start of `text`.
fn raw_string(text: &str) -> Option<usize> {
    let hashes = text.bytes().take_while(|&b| b == b'#').count();
    if !text[hashes..].starts_with('"') {
        return None;
    }
    let close = format!("\"{}", "#".repeat(hashes));
    let body = &text[hashes + 1..];
    body.find(&close).map(|end| hashes + 1 + end + close.len())
}

/// The length of a string body after its opening quote, up to and with the closing quote.
fn string_body(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    text.len()
}

/// The length of a character body after its opening quote, with the closing quote.
fn char_body(text: &str) -> Option<usize> {
    let first = text.chars().next()?;
    let len = if first == '\\' {
        escape_len(text)?
    } else if matches!(first, '\'' | '\n' | '\r' | '\t') {
        return None;
    } else {
        first.len_utf8()
    };
    text[len..].starts_with('\'').then_some(len + 1)
}

fn escape_len(text: &str) -> Option<usize> {
    let rest = &text[1..];
    if rest.starts_with("u{") {
        rest.find('}').map(|end| end + 2)
    } else if rest.starts_with('x') {
        Some(HEX_ESCAPE_LEN.min(text.len()))
    } else {
        rest.chars().next().map(|c| 1 + c.len_utf8())
    }
}

fn digits(text: &str, ok: impl Fn(u8) -> bool) -> usize {
    text.bytes().take_while(|&b| ok(b) || b == b'_').count()
}

const INTEGER_SUFFIXES: &[&str] = &[
    "u128", "usize", "i128", "isize", "u16", "u32", "u64", "i16", "i32", "i64", "u8", "i8",
];

fn integer_len(text: &str) -> usize {
    let radix = [
        ("0x", u8::is_ascii_hexdigit as fn(&u8) -> bool),
        ("0o", |b: &u8| (b'0'..=b'7').contains(b)),
        ("0b", |b: &u8| matches!(b, b'0' | b'1')),
    ];
    let mut len = 0;
    for (prefix, ok) in radix {
        if let Some(body) = text.strip_prefix(prefix) {
            let underscores = body.bytes().take_while(|&b| b == b'_').count();
            let n = digits(&body[underscores..], |b| ok(&b));
            if n > 0 && ok(&body.as_bytes()[underscores]) {
                len = prefix.len() + underscores + n;
            }
            break;
        }
    }
    if len == 0 {
        len = digits(text, |b| b.is_ascii_digit());
    }
    let suffix = INTEGER_SUFFIXES
        .iter()
        .find(|s| text[len..].starts_with(**s))
        .map_or(0, |s| s.len());
    len + suffix
}

fn float_len(text: &str) -> usize {
    let mut len = digits(text, |b| b.is_ascii_digit());
    let rest = &text[len..];
    if rest.starts_with('.') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
        len += 1 + digits(&rest[1..], |b| b.is_ascii_digit());
    } else if rest.starts_with('.') && dot_possible(&rest[1..]) {
        return len + 1;
    }
    len += exponent(&text[len..]);
    if text[len..].starts_with("f32") || text[len..].starts_with("f64") {
        len += FLOAT_SUFFIX_LEN;
    }
    len
}

fn dot_possible(next: &str) -> bool {
    match next.chars().next() {
        Some('.' | '_') => false,
        Some('f') => next.starts_with("f32") || next.starts_with("f64"),
        Some(c) => !c.is_ascii_alphabetic(),
        None => true,
    }
}

fn exponent(text: &str) -> usize {
    if !text.starts_with(['e', 'E']) {
        return 0;
    }
    let mut i = 1;
    if text[i..].starts_with(['+', '-']) {
        i += 1;
    }
    i += text[i..].bytes().take_while(|&b| b == b'_').count();
    let n = digits(&text[i..], |b| b.is_ascii_digit());
    if text[i..].starts_with(|c: char| c.is_ascii_digit()) {
        i + n
    } else {
        0
    }
}
