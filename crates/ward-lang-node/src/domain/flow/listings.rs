//! Marks a function whose result lists an entry of a directory only for a key that starts the name
//! of an entry, as `NodeListings`, `NodeListingCache`, `NodeListingList` and `NodeListingLoop` do:
//! it returns only `cache[p]`, where `cache` starts empty at the top of the file and only this
//! function mentions it, and it fills a list only inside `if (entry.startsWith(`${p}...`))` in a
//! loop over `readdirSync(...)`. The site is named `<prefix-listing>`.
//!
//! shortcut: a caller that changes the returned list is not followed, and only the synchronous
//! `readdirSync` is read.

use super::shapes::plain_site;
use super::syntax::body;
use super::tokens::Tokens;
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{ControlFlowBuilder, FlowSiteKind, Span, SyntaxNode};

/// The offsets of the `{` that opens the body from the first token of `LOOP` and from the end of a template in `TAIL`.
const LOOP_OPEN: isize = 7;
const TAIL_OPEN: isize = 3;

const PREFIX_LISTING: &str = "<prefix-listing>";
const ENDS: [&str; 3] = [";", "}", ""];
/// The tokens of `cache[key]`.
const INDEXED: isize = 4;
const LOOP: [&str; 8] = ["for", "(", "const", "*", "of", "*", ")", "{"];
const TAIL: [&str; 4] = ["`", ")", ")", "{"];
const HEAD_LENGTH: isize = 10;

/// The objects that start empty at the top of the file, with the places that mention them.
pub(super) struct Listings {
    caches: HashMap<String, Vec<i64>>,
}

/// The tokens of a block, from its `{` to its `}`.
#[derive(Debug, Clone, Copy)]
struct Range {
    from: isize,
    to: isize,
}

impl Range {
    const fn holds(self, index: isize) -> bool {
        index > self.from && index < self.to
    }
}

/// What the writes of the cache put in: the names of the members, and where they are.
struct Written {
    members: Vec<String>,
    places: Vec<isize>,
}

impl Listings {
    pub(super) const fn new(caches: HashMap<String, Vec<i64>>) -> Self {
        Self { caches }
    }

    /// Records the mark in the entry block when the function is such a function.
    pub(super) fn mark(
        &self,
        function: Option<&SyntaxNode>,
        parameters: &[String],
        flow: &mut ControlFlowBuilder,
    ) {
        let Some(function) = function else {
            return;
        };
        if parameters.len() != 1 || self.caches.is_empty() {
            return;
        }
        let Some(body) = body(function) else {
            return;
        };
        let tokens = Tokens::of(body);
        if let Some(name) = self.list(&tokens, &parameters[0], function.span) {
            let mut site = plain_site(
                FlowSiteKind::Call,
                PREFIX_LISTING,
                parameters[0].clone(),
                Vec::new(),
                function.span,
            );
            site.annotations = vec![name].into();
            let last = flow.current();
            flow.move_to(ControlFlowBuilder::ENTRY);
            flow.record(Vec::new(), vec![site]);
            flow.move_to(last);
        }
    }

    fn list(&self, tokens: &Tokens<'_>, key: &str, function: Span) -> Option<String> {
        let cache = self.cache_of(tokens, key, function)?;
        let frames = frames(tokens, key)?;
        if !returns_only_cache(tokens, &cache, key) {
            return None;
        }
        let written = written(tokens, &cache, key)?;
        let list = written.members.first()?.clone();
        filled(tokens, &list, &frames, &written.places).then_some(list)
    }

    fn cache_of(&self, tokens: &Tokens<'_>, key: &str, function: Span) -> Option<String> {
        for index in 0..tokens.size() {
            let name = tokens.text(index);
            let Some(mentions) = self.caches.get(name) else {
                continue;
            };
            if tokens.is(index, &[name, "[", key, "]"]) {
                let start = i64::try_from(function.start_offset()).unwrap_or(i64::MAX);
                let end = i64::try_from(function.end_offset()).unwrap_or(i64::MAX);
                let closed = mentions
                    .iter()
                    .all(|&offset| offset >= start && offset < end);
                return closed.then(|| name.to_owned());
            }
        }
        None
    }
}

fn returns_only_cache(tokens: &Tokens<'_>, cache: &str, key: &str) -> bool {
    (0..tokens.size()).all(|index| {
        !tokens.is_keyword(index, "return")
            || tokens.is(index + 1, &[cache, "[", key, "]"])
            && ENDS.contains(&tokens.text(index + INDEXED + 1))
    })
}

fn written(tokens: &Tokens<'_>, cache: &str, key: &str) -> Option<Written> {
    let mut found = Written {
        members: Vec::new(),
        places: Vec::new(),
    };
    let mut wrote = false;
    for index in 0..tokens.size() {
        if tokens.text(index) != cache || tokens.text(index - 1) == "." {
            continue;
        }
        let end = index + INDEXED;
        if !tokens.is(index, &[cache, "[", key, "]"]) {
            return None;
        }
        if tokens.is(end, &["=", "{"]) {
            wrote = literal(tokens, end + 1, &mut found);
            if !wrote {
                return None;
            }
        } else if !read(tokens, index) {
            return None;
        }
    }
    wrote.then_some(found)
}

fn read(tokens: &Tokens<'_>, index: isize) -> bool {
    let after = tokens.text(index + INDEXED);
    tokens.is(index - 2, &["if", "("]) && after == ")"
        || tokens.text(index - 1) == "return" && ENDS.contains(&after)
}

fn literal(tokens: &Tokens<'_>, open: isize, found: &mut Written) -> bool {
    let close = tokens.closing(open);
    for index in open + 1..close {
        let name = tokens.kind(index) == "Identifier";
        if !name && !tokens.is_punctuation(index, ",") && !tokens.is_punctuation(index, ":") {
            return false;
        }
        if name
            && matches!(tokens.text(index - 1), "{" | ",")
            && matches!(tokens.text(index + 1), "," | "}")
        {
            found.members.push(tokens.text(index).to_owned());
            found.places.push(index);
        }
    }
    close > open
}

fn filled(tokens: &Tokens<'_>, list: &str, frames: &[Range], writes: &[isize]) -> bool {
    let mut declarations = 0;
    for index in 0..tokens.size() {
        if tokens.text(index) != list || tokens.text(index - 1) == "." {
            continue;
        }
        if declaration(tokens, index) {
            declarations += 1;
        } else if !push(tokens, index, frames) && !writes.contains(&index) {
            return false;
        }
    }
    declarations == 1
}

fn push(tokens: &Tokens<'_>, index: isize, frames: &[Range]) -> bool {
    tokens.is(index + 1, &[".", "push", "("]) && frames.iter().any(|frame| frame.holds(index))
}

fn declaration(tokens: &Tokens<'_>, index: isize) -> bool {
    if !matches!(tokens.text(index - 1), "const" | "let") {
        return false;
    }
    let mut next = index + 1;
    while next < tokens.size()
        && !tokens.is_punctuation(next, "=")
        && !tokens.is_punctuation(next, ";")
    {
        next += 1;
    }
    tokens.is(next, &["=", "[", "]"])
}

fn frames(tokens: &Tokens<'_>, key: &str) -> Option<Vec<Range>> {
    for index in 0..tokens.size() {
        let Some(found) = tokens.matches(index, &LOOP) else {
            continue;
        };
        if listed(tokens, found[1]) {
            let open = index + LOOP_OPEN;
            let ranges = frames_in(tokens, found[0], key, open);
            if !ranges.is_empty() {
                return Some(ranges);
            }
        }
    }
    None
}

fn frames_in(tokens: &Tokens<'_>, entry: &str, key: &str, open: isize) -> Vec<Range> {
    let close = tokens.closing(open);
    (open..close)
        .filter_map(|index| frame(tokens, index, entry, key))
        .collect()
}

fn frame(tokens: &Tokens<'_>, index: isize, entry: &str, key: &str) -> Option<Range> {
    let head = [
        "if",
        "(",
        entry,
        ".",
        "startsWith",
        "(",
        "`",
        "${",
        key,
        "}",
    ];
    if !tokens.is(index, &head) {
        return None;
    }
    let mut next = index + HEAD_LENGTH;
    while tokens.kind(next) == "TemplateStringAtom" {
        next += 1;
    }
    let open = next + TAIL_OPEN;
    tokens.is(next, &TAIL).then(|| Range {
        from: open,
        to: tokens.closing(open),
    })
}

fn listed(tokens: &Tokens<'_>, listing: &str) -> bool {
    let mut mentions = 0;
    let mut declared = false;
    for index in 0..tokens.size() {
        if tokens.text(index) == listing && tokens.text(index - 1) != "." {
            mentions += 1;
            declared |= tokens.is(index - 1, &["const", listing, "=", "readdirSync", "("])
                || tokens.is(
                    index - 1,
                    &["const", listing, "=", "*", ".", "readdirSync", "("],
                );
        }
    }
    declared && mentions == 2
}
