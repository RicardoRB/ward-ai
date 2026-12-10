//! The token scan of `FlowStripper`: reads the tokens once, keeps a stack of open brackets that
//! tells a parameter list, a parenthesized cast, a class body and an object apart, and blanks the
//! Flow syntax it finds. Flow syntax it does not know is left in place.

use super::blanker::Blanker;
use super::kind::Kind;
use super::state::{FrameKind, State};
use super::statements::Statements;
use super::tokens::{Tokens, is_closer, is_opener};
use super::types::Types;
use std::collections::HashMap;

const COMPONENT: &str = "component";
const HOOK: &str = "hook";
const ENUM: &str = "enum";
const MATCH: &str = "match";
const COMPONENT_AS_FUNCTION: &str = "function ";

const STATEMENT_WORDS: &[&str] = &[
    "type",
    "opaque",
    "interface",
    "declare",
    "export",
    "import",
    COMPONENT,
    HOOK,
    ENUM,
];

/// The scan over the tokens of one text, with the text it blanks.
pub(super) struct Stripper<'a> {
    pub(super) t: &'a Tokens,
    pub(super) types: Types<'a>,
    statements: Statements<'a>,
    pub(super) state: State,
    pub(super) blanker: Blanker,
    /// Where to continue the scan when the tokens at an index were blanked ahead (`FlowMatches`).
    pub(super) jumps: HashMap<isize, isize>,
}

/// Returns `text` with its Flow type syntax blanked: of the same UTF-16 length, with the same
/// line breaks.
pub(super) fn strip_always(text: &str) -> String {
    let tokens = Tokens::of(text);
    let types = Types { t: &tokens };
    let mut stripper = Stripper {
        t: &tokens,
        types,
        statements: Statements { t: &tokens, types },
        state: State::new(),
        blanker: Blanker::new(text, &tokens),
        jumps: HashMap::new(),
    };
    stripper.run();
    stripper.blanker.result()
}

impl Stripper<'_> {
    fn run(&mut self) {
        let mut at = 0;
        while at < self.t.size() {
            let from = self.jumps.get(&at).copied().unwrap_or(at);
            at = self.step(from);
        }
    }

    fn step(&mut self, at: isize) -> isize {
        if STATEMENT_WORDS.contains(&self.t.text(at)) && self.starts_statement(at) {
            let next = self.statement_at(at);
            if next > 0 {
                return next;
            }
        }
        if self.state.header_pending && !self.continues_header(at) {
            self.state.header_pending = false;
        }
        if self.t.is_text(at, MATCH) {
            let in_class = self.state.top_kind() == FrameKind::Class;
            let statement = self.starts_statement(at);
            let next = self.rewrite_match(at, statement, in_class);
            if next > 0 {
                return next;
            }
        }
        let kind = self.t.kind(at);
        if is_opener(kind) {
            return self.open(at);
        }
        if is_closer(kind) {
            return self.close(at);
        }
        self.token(at, kind)
    }

    fn token(&mut self, at: isize, kind: Kind) -> isize {
        match kind {
            Kind::Colon => self.colon(at),
            Kind::QuestionMark => self.question(at),
            Kind::LessThan => self.less_than(at),
            Kind::As => self.as_cast(at),
            Kind::Plus | Kind::Minus => self.variance(at),
            Kind::Comma | Kind::SemiColon => self.separator(at),
            _ => self.word(at),
        }
    }

    fn continues_header(&self, at: isize) -> bool {
        self.t.word(at)
            || self.t.is(at, Kind::Multiply)
            || self.t.is(at, Kind::LessThan)
            || self.t.is(at, Kind::OpenParen)
    }

    pub(super) fn starts_statement(&self, at: isize) -> bool {
        let previous = self.blanker.previous(at);
        if previous < 0 {
            return true;
        }
        let t = self.t;
        let kind = t.kind(previous);
        (t.is_text(at, COMPONENT) || t.is_text(at, HOOK)) && self.after_export(previous)
            || t.is_text(at, ENUM) && t.is(previous, Kind::Export)
            || matches!(kind, Kind::SemiColon | Kind::OpenBrace | Kind::CloseBrace)
            || t.at(at).line > t.at(previous).line
    }

    /// `export component` and `export default component`.
    fn after_export(&self, previous: isize) -> bool {
        self.t.is(previous, Kind::Export)
            || self.t.is(previous, Kind::Default) && self.t.is(previous - 1, Kind::Export)
    }

    fn statement_at(&mut self, at: isize) -> isize {
        if self.statements.is_component(at) {
            self.blanker
                .overwrite(self.t.at(at).start, COMPONENT_AS_FUNCTION);
            self.state.header_pending = true;
            self.state.component_pending = true;
            return at + 1;
        }
        if self.statements.is_hook(at) {
            self.state.header_pending = true;
            return at + 1;
        }
        if self.is_enum(at) {
            let rewritten = self.rewrite_enum(at);
            if rewritten > 0 {
                return rewritten;
            }
        }
        let end = self.statements.statement(at);
        if end > 0 {
            self.blanker.blank(self.t, at, end);
            return end;
        }
        if self.t.is_text(at, "import") {
            self.blank_import_specifiers(at);
        }
        -1
    }
}
