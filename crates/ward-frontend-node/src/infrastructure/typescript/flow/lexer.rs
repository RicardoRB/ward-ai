//! A hand-written port of the ANTLR `JavaScriptLexer.g4` with JSX and Flow on, and of its base
//! class `JavaScriptLexerBase`: the same tokens, types and channels, chosen by longest match with
//! rule order for ties. It reads code points, as ANTLR's `CodePointCharStream` does.

use super::kind::Kind;

/// One token: its type, its code-point range `[start, stop)`, the line it starts on, and whether
/// it is on the default channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::infrastructure::typescript) struct Raw {
    pub(in crate::infrastructure::typescript) kind: Kind,
    pub(in crate::infrastructure::typescript) start: usize,
    pub(in crate::infrastructure::typescript) stop: usize,
    pub(in crate::infrastructure::typescript) line: usize,
    pub(in crate::infrastructure::typescript) default: bool,
}

/// The lexer modes of the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Default,
    Template,
    JsxTag,
    JsxChild,
    JsxCloseTag,
}

/// Which `<` opens a JSX element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::infrastructure::typescript) enum Jsx {
    /// As the JavaScript grammar reads it.
    On,
    /// Never, as in a `.ts` file, where `<` opens type parameters, a type argument or a cast.
    Off,
    /// As a `.tsx` file has it: also none that opens the type parameters of a generic signature, or
    /// that follows a word which names something.
    Tsx,
}

/// What a rule does once its token is chosen: the embedded actions and mode commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    None,
    OpenBrace,
    CloseBrace,
    TemplateOpen,
    TemplateClose,
    JsxOpenBrace,
    StringLiteral,
    Push(Mode),
    Pop,
    PopPush(Mode),
    PopPop,
}

/// A match of one rule at the current position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Scan {
    pub(super) kind: Kind,
    pub(super) len: usize,
    pub(super) action: Action,
}

impl Scan {
    pub(super) fn new(kind: Kind, len: usize) -> Self {
        Self {
            kind,
            len,
            action: Action::None,
        }
    }

    pub(super) fn with(kind: Kind, len: usize, action: Action) -> Self {
        Self { kind, len, action }
    }
}

/// The lexer state of `JavaScriptLexerBase`, with JSX and Flow on.
pub(super) struct Lexer<'a> {
    pub(super) chars: &'a [char],
    pub(super) pos: usize,
    line: usize,
    mode: Mode,
    modes: Vec<Mode>,
    /// The type of the most recent token on the default channel.
    pub(super) last: Option<Kind>,
    /// Whether a `<` that opens Flow type parameters is kept apart from JSX.
    pub(super) flow: bool,
    pub(super) jsx: Jsx,
    /// The text of the most recent token on the default channel, and whether a `.` stands before it.
    pub(super) named: (bool, std::ops::Range<usize>),
    strict: bool,
    scope_strict: Vec<bool>,
    brace_nesting: usize,
    jsx_containers: Vec<usize>,
    depth: usize,
    template_depths: Vec<usize>,
}

/// Reads every token of `chars`, hidden ones included; `flow` keeps Flow type parameter lists
/// out of JSX, as `setFlow(true)` does.
pub(in crate::infrastructure::typescript) fn lex(chars: &[char], flow: bool) -> Vec<Raw> {
    lex_as(chars, flow, Jsx::On)
}

/// Reads every token of `chars` with the JSX of one dialect and Flow off.
pub(in crate::infrastructure::typescript) fn lex_dialect(chars: &[char], jsx: Jsx) -> Vec<Raw> {
    lex_as(chars, false, jsx)
}

fn lex_as(chars: &[char], flow: bool, jsx: Jsx) -> Vec<Raw> {
    let mut lexer = Lexer {
        chars,
        pos: 0,
        line: 1,
        mode: Mode::Default,
        modes: Vec::new(),
        last: None,
        flow,
        jsx,
        named: (false, 0..0),
        strict: false,
        scope_strict: Vec::new(),
        brace_nesting: 0,
        jsx_containers: Vec::new(),
        depth: 0,
        template_depths: Vec::new(),
    };
    let mut out = Vec::new();
    while lexer.pos < chars.len() {
        let start = lexer.pos;
        let line = lexer.line;
        match lexer.scan() {
            Some(scan) => {
                let raw = lexer.accept(scan, start, line);
                out.push(raw);
            }
            // A token recognition error: ANTLR reports it and drops one character.
            None => lexer.advance(1),
        }
    }
    out
}

// Reading and scanning characters.
impl Lexer<'_> {
    /// The character `k` places after the current one.
    pub(super) fn ch(&self, k: usize) -> Option<char> {
        self.chars.get(self.pos + k).copied()
    }

    /// Tells whether the input at the current position starts with `text`.
    pub(super) fn starts(&self, text: &str) -> bool {
        text.chars().enumerate().all(|(k, c)| self.ch(k) == Some(c))
    }

    pub(super) fn strict(&self) -> bool {
        self.strict
    }

    /// Tells whether a `}` closes a template substitution here.
    pub(super) fn in_template(&self) -> bool {
        self.template_depths.last() == Some(&self.depth)
    }

    fn scan(&self) -> Option<Scan> {
        match self.mode {
            Mode::Default => Some(self.scan_default()),
            Mode::Template => self.scan_template(),
            Mode::JsxTag => self.scan_jsx_tag(),
            Mode::JsxChild => Some(self.scan_jsx_child()),
            Mode::JsxCloseTag => self.scan_jsx_close(),
        }
    }

    fn advance(&mut self, len: usize) {
        let end = (self.pos + len).min(self.chars.len());
        self.line += self.chars[self.pos..end]
            .iter()
            .filter(|&&c| c == '\n')
            .count();
        self.pos = end;
    }

    fn accept(&mut self, scan: Scan, start: usize, line: usize) -> Raw {
        let text: String = self.chars[start..start + scan.len].iter().collect();
        self.act(scan.action, &text);
        self.advance(scan.len);
        let default = !matches!(
            scan.kind,
            Kind::MultiLineComment
                | Kind::SingleLineComment
                | Kind::WhiteSpaces
                | Kind::LineTerminator
                | Kind::HtmlComment
                | Kind::CDataComment
                | Kind::UnexpectedCharacter
        );
        if default {
            self.named = (self.last == Some(Kind::Dot), start..start + scan.len);
            self.last = Some(scan.kind);
        }
        Raw {
            kind: scan.kind,
            start,
            stop: start + scan.len,
            line,
            default,
        }
    }

    fn act(&mut self, action: Action, text: &str) {
        match action {
            Action::None => {}
            Action::OpenBrace => self.open_brace(),
            Action::CloseBrace => self.close_brace(),
            Action::TemplateOpen => self.template_open(),
            Action::TemplateClose => self.template_close(),
            Action::JsxOpenBrace => self.jsx_open_brace(),
            Action::StringLiteral => self.string_literal(text),
            Action::Push(mode) => self.push(mode),
            Action::Pop => self.pop(),
            Action::PopPush(mode) => {
                self.pop();
                self.push(mode);
            }
            Action::PopPop => {
                self.pop();
                self.pop();
            }
        }
    }
}

// Braces, strings and templates.
impl Lexer<'_> {
    fn push(&mut self, mode: Mode) {
        self.modes.push(self.mode);
        self.mode = mode;
    }

    fn pop(&mut self) {
        if let Some(mode) = self.modes.pop() {
            self.mode = mode;
        }
    }

    fn open_brace(&mut self) {
        self.depth += 1;
        self.brace_nesting += 1;
        self.strict = self.scope_strict.last() == Some(&true);
        self.scope_strict.push(self.strict);
    }

    fn close_brace(&mut self) {
        self.strict = self.scope_strict.pop().unwrap_or(false);
        self.depth = self.depth.saturating_sub(1);
        if self.jsx_containers.last() == Some(&self.brace_nesting) {
            self.jsx_containers.pop();
            self.pop();
        }
        self.brace_nesting = self.brace_nesting.saturating_sub(1);
    }

    fn jsx_open_brace(&mut self) {
        self.open_brace();
        self.jsx_containers.push(self.brace_nesting);
        self.push(Mode::Default);
    }

    fn template_open(&mut self) {
        self.depth += 1;
        self.template_depths.push(self.depth);
        self.push(Mode::Default);
    }

    fn template_close(&mut self) {
        self.template_depths.pop();
        self.depth = self.depth.saturating_sub(1);
        self.pop();
    }

    /// `'use strict'` right after the start of the file or a `{` turns strict mode on.
    fn string_literal(&mut self, text: &str) {
        let directive_place = matches!(self.last, None | Some(Kind::OpenBrace));
        if directive_place && (text == "\"use strict\"" || text == "'use strict'") {
            self.scope_strict.pop();
            self.strict = true;
            self.scope_strict.push(true);
        }
    }

    fn scan_template(&self) -> Option<Scan> {
        let c = self.ch(0)?;
        match c {
            '`' => Some(Scan::with(Kind::BackTick, 1, Action::Pop)),
            '$' if self.ch(1) == Some('{') => Some(Scan::with(
                Kind::TemplateStringStartExpression,
                2,
                Action::TemplateOpen,
            )),
            '\\' => self
                .ch(1)
                .map(|_| Scan::new(Kind::TemplateStringEscapeAtom, 2)),
            _ => Some(Scan::new(Kind::TemplateStringAtom, 1)),
        }
    }
}
