//! Whether two tokens on one line take a space, none, or keep the gap they had (`CSharpSpacing`).

use super::roles::Role;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Space,
    None,
    Keep,
}

const NONE_BEFORE: &[&str] = &[",", ";", ")", "]", ".", "::", "->", "..", ":"];
const NONE_AFTER: &[&str] = &["(", "[", ".", "::", "->", ".."];
const NONE_AFTER_CLOSER: &[&str] = &["(", "[", ")", "]", ",", ";", ".", ">"];
const BINARY: &[&str] = &[
    "=", "==", "!=", "<=", ">=", "&&", "||", "??", "??=", "=>", "+=", "-=", "*=", "/=", "%=",
    "&=", "|=", "^=", "<<=",
];
const KEYWORDS_BEFORE_PAREN: &[&str] = &[
    "if", "for", "foreach", "while", "switch", "catch", "using", "lock", "fixed", "when", "return",
    "throw", "await", "in", "is", "and", "or", "not", "case", "select", "group", "join", "let",
    "from", "where", "orderby", "static", "var", "async", "ref", "out", "params",
];

/// Two neighbouring tokens and their roles.
pub(super) struct Spacing<'a> {
    pub(super) prev: &'a str,
    pub(super) prev_role: Role,
    pub(super) next: &'a str,
    pub(super) next_role: Role,
}

impl Spacing<'_> {
    pub(super) fn kind(&self) -> Kind {
        let shift = self.prev_role == Role::ShiftPart && self.next_role == Role::ShiftPart;
        if shift || self.no_space_before() || self.no_space_after() {
            Kind::None
        } else if self.space_required() {
            Kind::Space
        } else if self.call_or_index() {
            Kind::None
        } else {
            Kind::Keep
        }
    }

    fn no_space_before(&self) -> bool {
        let colon = self.next == ":" && self.next_role == Role::None;
        let listed = NONE_BEFORE.contains(&self.next)
            && self.next != ":"
            && self.next_role != Role::Spread;
        let role = matches!(
            self.next_role,
            Role::GenericOpen
                | Role::GenericClose
                | Role::Nullable
                | Role::NullConditional
                | Role::Postfix
        );
        colon || listed || role
    }

    fn no_space_after(&self) -> bool {
        let angle = matches!(
            self.prev_role,
            Role::GenericOpen | Role::Prefix | Role::CastClose | Role::NullConditional
        );
        let closer = matches!(self.prev_role, Role::GenericClose | Role::Nullable)
            && NONE_AFTER_CLOSER.contains(&self.next);
        let spread = self.prev_role == Role::Spread && !is_word(self.next);
        let operator = self.prev_role == Role::OperatorName && self.next == "(";
        let listed = NONE_AFTER.contains(&self.prev) && self.prev_role != Role::Spread;
        angle || closer || spread || operator || listed
    }

    fn space_required(&self) -> bool {
        self.operator_space() || self.brace_space() || self.word_space() || self.separator_space()
    }

    fn separator_space(&self) -> bool {
        matches!(self.prev, "," | ";" | ":")
            || KEYWORDS_BEFORE_PAREN.contains(&self.prev) && self.next == "("
    }

    fn operator_space(&self) -> bool {
        if self.prev_role == Role::OperatorName || self.next_role == Role::OperatorName {
            return self.next_role == Role::OperatorName;
        }
        [self.prev_role, self.next_role]
            .iter()
            .any(|r| matches!(r, Role::Binary | Role::ColonSpaced))
            || BINARY.contains(&self.prev)
            || BINARY.contains(&self.next)
    }

    fn brace_space(&self) -> bool {
        [self.prev, self.next].iter().any(|t| *t == "{" || *t == "}")
    }

    fn word_space(&self) -> bool {
        let closer = matches!(self.prev_role, Role::GenericClose | Role::Nullable)
            || self.prev == ")"
            || self.prev == "]";
        let spread = self.prev_role == Role::Spread && is_word(self.next);
        is_word(self.prev) && is_word(self.next) || closer && is_word(self.next) || spread
    }

    fn call_or_index(&self) -> bool {
        let opener = self.next == "(" || self.next == "[";
        let callee = is_word(self.prev)
            || self.prev == ")"
            || self.prev == "]" && self.next == "["
            || self.prev_role == Role::GenericClose;
        opener && callee
    }
}

/// Whether a token starts like a word: a letter, a digit, `_`, `@`, a quote or `$`.
fn is_word(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c.is_numeric() || "_@\"'$".contains(c))
}
