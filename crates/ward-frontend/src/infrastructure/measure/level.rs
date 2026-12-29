//! One open bracket or `#if`, or the file itself, and what its current statement has shown so far: enough
//! to write the statement's head again around a piece that is cut from inside the bracket.

/// What the block of a level holds, where that changes its head.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Block {
    #[default]
    Plain,
    /// The cases of a `switch`.
    Switch,
    /// The constants of an `enum`, and whether the `;` that ends them has been read.
    Enum { members: bool },
}

impl Block {
    /// The block that opens after `keyword`.
    pub(super) fn after(keyword: Option<&str>) -> Self {
        match keyword {
            Some("switch") => Self::Switch,
            Some("enum") => Self::Enum { members: false },
            _ => Self::Plain,
        }
    }

    /// A `;` was read in the block.
    pub(super) fn statement_ended(&mut self) {
        if let Self::Enum { members } = self {
            *members = true;
        }
    }
}

/// One level of bracket nesting.
#[derive(Debug, Default)]
pub(super) struct Level {
    /// The bracket that opened the level, `#` for an `#if`, or 0 for the file itself.
    pub(super) open: u8,
    /// Where that bracket stands.
    pub(super) at: usize,
    /// The lines of an `#if` and its `#elif` and `#else` so far.
    pub(super) directives: String,
    /// Whether `;` ends a statement of this level.
    pub(super) statements: bool,
    /// Where the current statement or element begins.
    pub(super) start: usize,
    /// The insides of the blocks closed since `start`, which a head leaves out.
    pub(super) elided: Vec<(usize, usize)>,
    pub(super) elided_bytes: usize,
    /// The end of the first `=` or `return` of the current statement.
    pub(super) assigned: Option<usize>,
    /// The end of the first `:` of an element inside braces or `[`: the key of a member.
    pub(super) keyed: Option<usize>,
    /// The `<` of the current statement that no `>` has closed.
    pub(super) angles: usize,
    /// Whether the current statement declares a type or a signature, whose commas stay together.
    pub(super) declares: bool,
    /// The word that decides what a block opened next is: `switch`, `enum` or a word with a tail.
    pub(super) keyword: Option<&'static str>,
    /// Whether the current statement is a function or a condition, whose `(` needs a block.
    pub(super) bodied: bool,
    /// What the block of the level holds.
    pub(super) block: Block,
    /// What the block needs after its closing bracket to stand alone.
    pub(super) tail: &'static str,
}

impl Level {
    /// A new statement or element begins at `at`.
    pub(super) fn begin(&mut self, at: usize) {
        self.start = at;
        self.elided.clear();
        self.elided_bytes = 0;
        self.assigned = None;
        self.keyed = None;
        self.angles = 0;
        self.declares = false;
        self.keyword = None;
        self.bodied = false;
    }

    /// The block from `from` to `to` closed inside the current statement.
    pub(super) fn elide(&mut self, from: usize, to: usize) {
        self.elided.push((from, to));
        self.elided_bytes += to - from;
    }

    pub(super) fn closing(&self) -> char {
        match self.open {
            b'(' => ')',
            b'[' => ']',
            _ => '}',
        }
    }

    /// Whether this level is an `#if`, which no bracket closes.
    pub(super) fn is_condition(&self) -> bool {
        self.open == b'#'
    }

    /// The file itself.
    pub(super) fn file() -> Self {
        Self { statements: true, ..Self::default() }
    }
}
