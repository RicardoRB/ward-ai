//! What the scanner has to know of each language: its comments and literals, where its statements
//! end, what a cut-off block needs to stay valid, and how large a piece may be.

/// The piece size of the tree-sitter languages: large enough that the heads and the parse of a
/// skeleton cost little, small enough that the tree of one piece is a few megabytes.
const TREE_SITTER_PIECE: usize = 16 * 1024;

/// The piece size of TypeScript and JavaScript, where the tree of a larger piece of a long chain
/// stays in the memory of the allocator.
const ECMA_PIECE: usize = 8 * 1024;

/// The piece size of Swift, whose parser keeps far more for each byte of the source, so that a
/// piece stays at some tens of megabytes.
const SMALL_PIECE: usize = 4 * 1024;

/// The piece size of Kotlin, whose parser keeps about 2.5 KB for each byte of the source.
const KOTLIN_PIECE: usize = 2 * 1024;

/// Which comments, strings and character literals the language has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Literals {
    Java,
    Kotlin,
    Python,
    Ecma,
    CSharp,
    Rust,
    Swift,
}

/// Where a statement ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    /// At `;` or at the `}` of its block.
    Terminated,
    /// Also at a line break that nothing continues.
    Lines,
    /// At a line break, and blocks are told by their indentation.
    Indented,
}

/// The table of one language.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Syntax {
    pub(super) literals: Literals,
    pub(super) layout: Layout,
    /// What a block that opens after one of these words needs after its `}` to stand alone.
    pub(super) tails: &'static [(&'static str, &'static str)],
    /// The source bytes a piece should have at least; it has at most twice as many, unless no
    /// place to cut it is found.
    pub(super) piece: usize,
}

const C_TAILS: &[(&str, &str)] = &[("try", "finally{}"), ("do", "while(0);")];

impl Syntax {
    const fn new(literals: Literals, layout: Layout, piece: usize) -> Self {
        Self { literals, layout, tails: &[], piece }
    }

    const fn with_tails(self, tails: &'static [(&'static str, &'static str)]) -> Self {
        Self { tails, ..self }
    }
}

pub(crate) static JAVA: Syntax =
    Syntax::new(Literals::Java, Layout::Terminated, TREE_SITTER_PIECE).with_tails(C_TAILS);
pub(crate) static CSHARP: Syntax =
    Syntax::new(Literals::CSharp, Layout::Terminated, TREE_SITTER_PIECE).with_tails(C_TAILS);
pub(crate) static ECMA: Syntax =
    Syntax::new(Literals::Ecma, Layout::Lines, ECMA_PIECE).with_tails(C_TAILS);
pub(crate) static RUST: Syntax = Syntax::new(Literals::Rust, Layout::Terminated, TREE_SITTER_PIECE);
pub(crate) static PYTHON: Syntax = Syntax::new(Literals::Python, Layout::Indented, TREE_SITTER_PIECE);
pub(crate) static KOTLIN: Syntax = Syntax::new(Literals::Kotlin, Layout::Lines, KOTLIN_PIECE)
    .with_tails(&[("try", "finally{}"), ("do", "while(false)")]);
pub(crate) static SWIFT: Syntax = Syntax::new(Literals::Swift, Layout::Lines, SMALL_PIECE)
    .with_tails(&[("repeat", "while true")]);
