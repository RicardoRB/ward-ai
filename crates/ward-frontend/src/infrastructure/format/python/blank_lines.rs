//! Sets the blank lines around definitions: two before a top-level `def` or `class` and after its
//! body, one before a method, none between a decorator and its definition or after a block opener.
//! A blank run inside a body is capped at one line; every other blank run keeps its size, capped
//! by the blank line option.

use super::chunk::{Chunk, Code};

const TOP_LEVEL_BLANKS: usize = 2;
const METHOD_BLANKS: usize = 1;

/// Applies the blank line rules to the chunks.
pub(super) fn apply(chunks: Vec<Chunk>, max_blank: usize) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut run: Vec<Chunk> = Vec::new();
    let mut previous: Option<Code> = None;
    let mut top_def = false;
    for chunk in chunks {
        let Chunk::Code(code) = chunk else {
            run.push(chunk);
            continue;
        };
        let wanted = target(previous.as_ref(), &code, top_def, max_blank);
        let wanted = body_target(&run, &code, wanted);
        out.append(&mut with_target(&mut run, wanted));
        top_def = next_top_def(&code, top_def);
        previous = Some(code.clone());
        out.push(Chunk::Code(code));
    }
    out.extend(without_trailing_blanks(run));
    out
}

/// The run of comments and blanks, with the blank lines before its first comment set to `target`
/// when there is one.
fn with_target(run: &mut Vec<Chunk>, target: Option<usize>) -> Vec<Chunk> {
    let taken = std::mem::take(run);
    match target {
        Some(count) => with_blanks(taken, count),
        None => taken,
    }
}

/// Caps a blank run inside a body at one line, unless a definition rule already sets it.
fn body_target(run: &[Chunk], code: &Code, target: Option<usize>) -> Option<usize> {
    if target.is_some() || code.depth == 0 || blank_count(run) <= METHOD_BLANKS {
        return target;
    }
    Some(METHOD_BLANKS)
}

fn blank_count(run: &[Chunk]) -> usize {
    run.iter()
        .map(|chunk| match chunk {
            Chunk::Blank(count) => *count,
            _ => 0,
        })
        .sum()
}

fn target(previous: Option<&Code>, code: &Code, top_def: bool, max_blank: usize) -> Option<usize> {
    let Some(previous) = previous else {
        return Some(0);
    };
    if code.depth == 0 {
        return top_level_target(previous, code, top_def, max_blank);
    }
    if code.is_def() {
        let none = previous.opens_block || previous.is_decorator();
        return Some(if none {
            0
        } else {
            METHOD_BLANKS.min(max_blank)
        });
    }
    None
}

fn top_level_target(
    previous: &Code,
    code: &Code,
    top_def: bool,
    max_blank: usize,
) -> Option<usize> {
    let two = TOP_LEVEL_BLANKS.min(max_blank);
    if code.is_def() || code.is_class() || code.is_decorator() {
        return Some(if previous.is_decorator() { 0 } else { two });
    }
    top_def.then_some(two)
}

fn next_top_def(code: &Code, top_def: bool) -> bool {
    if code.depth != 0 || code.is_decorator() {
        return top_def;
    }
    code.is_def() || code.is_class()
}

/// Replaces the blank lines before the first comment of a run with the target count.
fn with_blanks(run: Vec<Chunk>, target: usize) -> Vec<Chunk> {
    let first_comment = run
        .iter()
        .position(|chunk| !chunk.is_blank())
        .unwrap_or(run.len());
    let mut result = Vec::new();
    if target > 0 {
        result.push(Chunk::Blank(target));
    }
    result.extend(run.into_iter().skip(first_comment));
    result
}

fn without_trailing_blanks(mut run: Vec<Chunk>) -> Vec<Chunk> {
    while run.last().is_some_and(Chunk::is_blank) {
        run.pop();
    }
    run
}
