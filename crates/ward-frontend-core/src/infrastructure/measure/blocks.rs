//! The indented blocks of Python that are open, each with the head line or lines that opened it.

/// What a continuation clause of a statement starts with.
pub(super) const CLAUSES: [&str; 4] = ["else", "elif", "except", "finally"];

/// One open block.
#[derive(Debug)]
struct Block {
    indent: usize,
    /// The head of the statement that opened the block.
    opener: String,
    /// The head of its `else`, `elif`, `except` or `finally` when the block is a later clause.
    clause: String,
}

impl Block {
    /// The head lines that open this block again, with an empty body for an earlier clause.
    fn head(&self, out: &mut String) {
        out.push_str(&self.opener);
        if !self.clause.is_empty() {
            out.push_str(&" ".repeat(self.indent + 1));
            out.push_str("pass\n");
            out.push_str(&self.clause);
        }
    }

    /// What a `try` block that is cut off needs after its body.
    fn tail(&self, out: &mut String) {
        if !self.clause.is_empty() || !self.opener.trim_start().starts_with("try") {
            return;
        }
        let pad = " ".repeat(self.indent);
        out.push_str(&format!("\n{pad}finally:\n{pad} pass"));
    }
}

/// The open blocks, outermost first, and the block that a clause may continue.
#[derive(Debug, Default)]
pub(super) struct Blocks {
    open: Vec<Block>,
    left: Option<Block>,
}

impl Blocks {
    /// The line `head`, indented by `indent`, opened a block.
    pub(super) fn enter(&mut self, indent: usize, head: &str) {
        let line = format!("{head}\n");
        let word = head.trim_start();
        let earlier = self.left.take().filter(|block| block.indent == indent);
        let block = match earlier {
            Some(block) if CLAUSES.iter().any(|clause| word.starts_with(clause)) => {
                Block { indent, opener: block.opener, clause: line }
            }
            _ => Block { indent, opener: line, clause: String::new() },
        };
        self.open.push(block);
    }

    /// The next line is indented by `indent`: the blocks it is not inside are closed.
    pub(super) fn close(&mut self, indent: usize) {
        while let Some(block) = self.open.pop_if(|block| block.indent >= indent) {
            self.left = Some(block);
        }
    }

    pub(super) fn depth(&self) -> usize {
        self.open.len()
    }

    pub(super) fn head_bytes(&self) -> usize {
        self.open.iter().map(|block| block.opener.len() + block.clause.len()).sum()
    }

    pub(super) fn heads(&self, out: &mut String) {
        self.open.iter().for_each(|block| block.head(out));
    }

    /// The body that the innermost block needs when it is given none.
    pub(super) fn empty_body(&self) -> Option<String> {
        self.open.last().map(|block| format!("{}pass", " ".repeat(block.indent + 1)))
    }

    pub(super) fn tails(&self, out: &mut String) {
        self.open.iter().rev().for_each(|block| block.tail(out));
    }
}
