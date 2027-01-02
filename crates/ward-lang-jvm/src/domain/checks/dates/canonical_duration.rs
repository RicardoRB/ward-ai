//! `canonical-duration`: a `Duration.ofX(n)` call whose count a larger unit holds exactly.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};

/// The factory names of `Duration`, smallest unit first, each with how many of it make one of the next.
const UNITS: [(&str, u64); 5] = [("ofNanos", 1_000_000), ("ofMillis", 1_000), ("ofSeconds", 60), ("ofMinutes", 60), ("ofHours", 24)];
const NEXT: [&str; 6] = ["ofMillis", "ofSeconds", "ofMinutes", "ofHours", "ofDays", ""];

/// The count of an integer literal argument, without its digit separators and `L` suffix.
fn literal(arguments: &str) -> Option<u64> {
    let inner = arguments.strip_prefix('(')?.strip_suffix(')')?;
    let digits = inner.trim_end_matches(['l', 'L']).replace('_', "");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|count| *count > 0)
}

/// The largest unit that holds `count` of the unit at `start` exactly, as `ofUnit(count)`.
fn canonical(start: usize, mut count: u64) -> Option<String> {
    let mut at = start;
    while at < UNITS.len() && count.is_multiple_of(UNITS[at].1) {
        count /= UNITS[at].1;
        at += 1;
    }
    (at > start).then(|| format!("Duration.{}({count})", NEXT[at - 1]))
}

/// A call such as `Duration.ofSeconds(86400)`.
pub fn canonical_duration() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "expression")
            .into_iter()
            .filter_map(|visit| {
                let [receiver, dot, call] = visit.node.children.as_slice() else {
                    return None;
                };
                let named = text(receiver);
                if dot.kind != "'.'" || call.kind != "methodCall" || !(named == "Duration" || named == "java.time.Duration") {
                    return None;
                }
                let method = text(kid(call, "identifier")?);
                let start = UNITS.iter().position(|(name, _)| *name == method)?;
                let count = literal(&text(kid(call, "arguments")?))?;
                canonical(start, count).map(|better| Hit::with(visit.node.span, better))
            })
            .collect()
    })
}
