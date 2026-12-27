//! Counts the syntax nodes of a file piece by piece (#1299), so that a file far over the gate's
//! limit is never held as one syntax tree.
//!
//! A scanner that keeps only the open brackets finds the places where the text can be cut. Each
//! piece is written back into the heads of what is open there, parsed by the language's own
//! counting parse, and the count of the heads alone is taken off. The sum is only an estimate, so
//! each piece leaves a tolerance: the verdict `Over` or `Within` is given from the pieces only when
//! the whole tolerance cannot change it. A file near the limit, one that is short, and one with a
//! piece that does not parse are counted whole.

mod blocks;
mod level;
mod literals;
mod pieces;
mod scanner;
mod syntax;

pub(crate) use syntax::{CSHARP, ECMA, JAVA, KOTLIN, PYTHON, RUST, SWIFT, Syntax};

use crate::infrastructure::source::{Shaped, counted};
use pieces::Pieces;
use ward_analysis_api::domain::port::NodeCount;

/// A file shorter than this many pieces is counted whole: its tree is small anyway.
const SHORTEST_IN_PIECES: usize = 4;

/// The stack of the counting thread. A long chain of operators makes a tree as deep as it is
/// long, and the builders walk trees by recursion; only the pages a count touches are used.
const COUNT_STACK: usize = 256 * 1024 * 1024;

/// What a count found, and how much it read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Measured {
    pub(crate) count: NodeCount,
    /// The bytes of source that were given to the parser, the skeletons not counted.
    pub(crate) read: usize,
}

/// Counts the nodes of `text` up to `max`, with `parse` as the counting parse of the language.
pub(crate) fn measure<P>(text: &str, max: u64, syntax: &Syntax, parse: P) -> Measured
where
    P: Fn(&str, u64) -> Result<Shaped, (usize, usize)> + Sync,
{
    let count = || {
        if text.len() < SHORTEST_IN_PIECES * syntax.piece {
            return whole(text, max, &parse, 0);
        }
        let mut pieces = Pieces::new(text, max, *syntax, &parse);
        let count = pieces.count();
        let read = pieces.read();
        count.map_or_else(|| whole(text, max, &parse, read), |count| Measured { count, read })
    };
    on_a_large_stack(&count)
}

fn on_a_large_stack(count: &(dyn Fn() -> Measured + Sync)) -> Measured {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .name("node-count".into())
            .stack_size(COUNT_STACK)
            .spawn_scoped(scope, count);
        match thread {
            Ok(thread) => thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            Err(error) => {
                log::debug!("event=node-count-thread-failed error={error}");
                count()
            }
        }
    })
}

/// The exact count, after `read` bytes were read in pieces.
fn whole<P>(text: &str, max: u64, parse: &P, read: usize) -> Measured
where
    P: Fn(&str, u64) -> Result<Shaped, (usize, usize)>,
{
    log::debug!("event=nodes-counted-whole bytes={} read_in_pieces={read}", text.len());
    Measured { count: counted(parse(text, max), max), read: read + text.len() }
}

#[cfg(test)]
mod tests;
