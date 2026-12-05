//! The code tokens of a source text, as `FlowTokens` and `FlowTokenReader` read them: comments,
//! whitespace, template text and JSX text are left out, a run of `>` is split so that
//! `Array<Array<T>>` closes two lists, and every bracket knows its partner.

use super::kind::Kind;
use super::lexer::{Raw, lex};
use super::lexer_literals::is_letter;

/// One code token: its type, text, UTF-16 range `[start, stop)` and 1-based line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tok {
    pub(super) kind: Kind,
    pub(super) text: String,
    pub(super) start: usize,
    pub(super) stop: usize,
    pub(super) line: usize,
}

/// Returned for an index outside the tokens, so a scan never needs a bounds check.
static END: Tok = Tok {
    kind: Kind::Eof,
    text: String::new(),
    start: usize::MAX,
    stop: usize::MAX,
    line: 0,
};

const SKIPPED: &[Kind] = &[
    Kind::TemplateStringAtom,
    Kind::TemplateStringEscapeAtom,
    Kind::JsxText,
    Kind::HashBangLine,
];

const GREATER_RUNS: &[Kind] = &[
    Kind::RightShiftArithmetic,
    Kind::RightShiftLogical,
    Kind::GreaterThanEquals,
    Kind::RightShiftArithmeticAssign,
    Kind::RightShiftLogicalAssign,
];

/// The brackets that open a pair.
pub(super) fn is_opener(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::OpenParen | Kind::OpenBracket | Kind::OpenBrace | Kind::TemplateStringStartExpression
    )
}

/// The brackets that close a pair.
pub(super) fn is_closer(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::CloseParen | Kind::CloseBracket | Kind::CloseBrace | Kind::TemplateCloseBrace
    )
}

/// The code tokens of a text, with the index of each bracket's partner.
pub(super) struct Tokens {
    tokens: Vec<Tok>,
    pairs: Vec<isize>,
}

impl Tokens {
    /// Reads the code tokens of `text`, with JSX on and Flow type parameter lists kept out of JSX.
    pub(super) fn of(text: &str) -> Self {
        let tokens = read(text);
        let pairs = pair(&tokens);
        Self { tokens, pairs }
    }

    pub(super) fn size(&self) -> isize {
        isize::try_from(self.tokens.len()).unwrap_or(isize::MAX)
    }

    pub(super) fn at(&self, index: isize) -> &Tok {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.tokens.get(i))
            .unwrap_or(&END)
    }

    pub(super) fn kind(&self, index: isize) -> Kind {
        self.at(index).kind
    }

    pub(super) fn text(&self, index: isize) -> &str {
        &self.at(index).text
    }

    pub(super) fn is(&self, index: isize, kind: Kind) -> bool {
        self.kind(index) == kind
    }

    pub(super) fn is_text(&self, index: isize, text: &str) -> bool {
        self.text(index) == text
    }

    /// Tells whether the token is a name or a keyword, which a type may start with.
    pub(super) fn word(&self, index: isize) -> bool {
        let tok = self.at(index);
        if tok.kind == Kind::JsxIdentifier {
            return false;
        }
        tok.text
            .chars()
            .next()
            .is_some_and(|c| is_letter(c) || c == '$' || c == '_')
    }

    /// The index of the bracket that closes, or opens, this one; -1 for another token.
    pub(super) fn partner(&self, index: isize) -> isize {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.pairs.get(i).copied())
            .unwrap_or(-1)
    }

    pub(super) fn same_line(&self, first: isize, second: isize) -> bool {
        self.at(first).line == self.at(second).line
    }
}

fn pair(tokens: &[Tok]) -> Vec<isize> {
    let mut partner = vec![-1_isize; tokens.len()];
    let mut open: Vec<usize> = Vec::new();
    for (i, tok) in tokens.iter().enumerate() {
        if is_opener(tok.kind) {
            open.push(i);
        } else if is_closer(tok.kind)
            && let Some(opener) = open.pop()
        {
            partner[opener] = index(i);
            partner[i] = index(opener);
        }
    }
    partner
}

fn index(i: usize) -> isize {
    isize::try_from(i).unwrap_or(isize::MAX)
}

/// Reads the default-channel tokens the stripper needs, with UTF-16 offsets.
pub(super) fn read(text: &str) -> Vec<Tok> {
    let chars: Vec<char> = text.chars().collect();
    let mut offsets = Vec::with_capacity(chars.len() + 1);
    let mut offset = 0;
    for c in &chars {
        offsets.push(offset);
        offset += c.len_utf16();
    }
    offsets.push(offset);
    let mut tokens = Vec::new();
    for raw in lex(&chars, true) {
        if raw.default && !SKIPPED.contains(&raw.kind) {
            add(&chars, &offsets, &mut tokens, raw);
        }
    }
    tokens
}

fn add(chars: &[char], offsets: &[usize], tokens: &mut Vec<Tok>, raw: Raw) {
    let start = offsets[raw.start];
    let stop = offsets[raw.stop];
    let text: String = chars[raw.start..raw.stop].iter().collect();
    if !GREATER_RUNS.contains(&raw.kind) {
        tokens.push(Tok {
            kind: raw.kind,
            text,
            start,
            stop,
            line: raw.line,
        });
        return;
    }
    for (i, c) in text.chars().enumerate() {
        tokens.push(Tok {
            kind: if c == '>' {
                Kind::MoreThan
            } else {
                Kind::Assign
            },
            text: c.to_string(),
            start: start + i,
            stop: start + i + 1,
            line: raw.line,
        });
    }
}
