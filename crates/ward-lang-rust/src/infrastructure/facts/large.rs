//! The bodies too heavy for the type inference, left out of the database before the first question.
//! Each body that [`weight`](super::weight) says can be too heavy is counted as the analyzer lowers
//! it, macros expanded, and one that is over the limit is blanked: the analyzer is given the file
//! with the same length and lines, the items the body declares and nothing else of it. The signature
//! stays, so callers see the function they saw; the facts of the body, its signature among them,
//! are dropped, and what it mentions counts as used by name ([`LeftOut`]), so that nothing is said
//! where a type is unknown and nothing is reported unused that the body uses. The counts of a file
//! are kept in the cache, so a run after an edit counts only the files whose counts can have changed.
use super::attribute_names;
use super::eviction::Handles;
use super::lines::Lines;
use super::queries;
use super::tested::{self, Tests};
use super::usage::captured_names;
use super::weight;
use ra_ap_hir::{self as hir, Semantics};
use ra_ap_hir_def::{DefWithBodyId, expr_store::Body, hir::{Expr, Literal}};
use ra_ap_ide_db::{ChangeWithProcMacros, RootDatabase, base_db::SourceDatabase as _};
use ra_ap_syntax::{AstNode, NodeOrToken, SyntaxKind, SyntaxNode, TextRange, WalkEvent, ast};
use ra_ap_vfs::FileId;
use ward_analysis_api::domain::port::AnalysisCache;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use ward_analysis_api::domain::types::{SpanFacts, UnitTypeFacts};

/// The name that stands for a left-out body: nothing declares it, so the body has no type.
const PLACEHOLDER: &str = "__ward_left_out";

/// What the database no longer holds of the project.
#[derive(Default)]
pub(super) struct LeftOut {
    files: BTreeMap<FileId, File>,
    /// The names of the files that left-out bodies include.
    included: BTreeSet<String>,
}

/// What the database no longer holds of one file.
#[derive(Default)]
pub(super) struct File {
    /// The names the left-out bodies of shipped code mention.
    pub(super) shipped: BTreeSet<String>,
    /// The names that those only tests build mention.
    pub(super) tests: BTreeSet<String>,
    /// The comments of the left-out bodies.
    comments: String,
    /// The bytes of the items whose bodies are left out, without the items those declare.
    ranges: Vec<Range<usize>>,
}

impl LeftOut {
    pub(super) fn file(&self, file: FileId) -> Option<&File> {
        self.files.get(&file)
    }

    /// Whether a left-out body of one of `files`, or a file that any left-out body includes,
    /// mentions `name`.
    pub(super) fn mentioned(&self, files: &[FileId], name: &str) -> bool {
        self.included.contains(name) || files.iter().filter_map(|file| self.file(*file)).any(|bodies| bodies.mentions(name))
    }
}

impl File {
    pub(super) fn mentions(&self, name: &str) -> bool {
        self.shipped.contains(name) || self.tests.contains(name)
    }

    pub(super) fn comments(&self, name: &str) -> bool {
        self.comments.contains(name)
    }

    /// Whether the byte at `offset` is of an item whose body is left out.
    pub(super) fn blanks(&self, offset: usize) -> bool {
        self.ranges.iter().any(|range| range.contains(&offset))
    }

    /// Removes the facts that start in an item whose body is left out.
    pub(super) fn drop_facts(&self, lines: &Lines<'_>, facts: &mut BTreeMap<String, SpanFacts>) {
        let spans: Vec<_> = self.ranges.iter().filter_map(|range| lines.span(range.clone()).ok()).filter_map(|span| tested::ends(&UnitTypeFacts::key(&span))).collect();
        facts.retain(|key, _| !tested::ends(key).is_some_and(|(start, _)| spans.iter().any(|(first, last)| *first <= start && start < *last)));
    }
}

/// A file with bodies that can be too heavy.
pub(super) struct Candidate<'a> {
    pub(super) path: &'a str,
    /// Where the items of those bodies start.
    pub(super) starts: &'a [u32],
    /// The key their counts are kept under, when the run has a cache.
    pub(super) key: Option<String>,
}

/// A body over the limit, as the cache keeps it.
#[derive(Clone, Copy)]
pub(super) struct Over {
    pub(super) start: u32,
    ints: u64,
    ops: u64,
    closures: u64,
}

/// The file of each unit and the roots of the tests, benches and examples.
type Files<'a> = (&'a BTreeMap<String, FileId>, &'a BTreeSet<FileId>);

/// What `work` gives; none when the analyzer panics in it. The keys are made for the whole run, so a
/// panic there would end it. None is decided over the limit then and nothing is kept, and the rule
/// that asks about the file meets the same panic, which the run reports as an error of that file.
pub(super) fn guarded<T>(what: &str, work: impl FnOnce() -> T) -> Option<T> {
    let done = catch_unwind(AssertUnwindSafe(work)).ok();
    if done.is_none() {
        log::info!("event=rust_facts_count_panicked path={what}");
    }
    done
}

/// For each of `candidates`, its path, how many bodies were counted and those over the limit, which
/// are written to `cache`: a count that panics writes nothing. A body the configuration leaves out is
/// not counted, and a file that no crate holds has none, which is kept too: the paths, the `mod` items
/// and the manifests, which the key holds, decide it.
pub(super) fn count(db: &Handles, (files, tests): Files<'_>, candidates: &[Candidate<'_>], cache: Option<&dyn AnalysisCache>) -> Vec<(String, usize, Vec<Over>)> {
    let mut counts = Vec::new();
    db.change(|db| {
        hir::attach_db(db, || {
            let sema = Semantics::new(db);
            let counting = Counting { tests: Tests { sema: &sema, roots: tests }, db, files };
            for candidate in candidates {
                let Some(&file) = files.get(candidate.path) else { continue };
                let tree = sema.attach_first_edition_opt(file).map(|file| sema.parse(file));
                let counted = guarded(candidate.path, || tree.map(|tree| counting.count(&tree, candidate.starts)).unwrap_or_default());
                let Some((bodies, over)) = counted else { continue };
                if let (Some(cache), Some(key)) = (cache, &candidate.key) {
                    cache.write(key, &encode(&over));
                }
                counts.push((candidate.path.to_owned(), bodies, over));
            }
        });
    });
    counts
}

/// Leaves the bodies of `over` (by path) out of `db`, which is not touched when there are none.
pub(super) fn leave_out(db: &Handles, (files, tests): Files<'_>, over: &BTreeMap<String, Vec<Over>>) -> LeftOut {
    let mut left_out = LeftOut::default();
    if over.is_empty() {
        return left_out;
    }
    let started = std::time::Instant::now();
    db.change(|db| {
        let mut change = ChangeWithProcMacros::default();
        let mut changed = false;
        hir::attach_db(db, || {
            let sema = Semantics::new(db);
            let counting = Counting { tests: Tests { sema: &sema, roots: tests }, db, files };
            for (path, bodies) in over {
                if let Some((file, text)) = counting.blanked(path, bodies, &mut left_out) {
                    change.change_file(file, Some(text));
                    changed = true;
                }
            }
        });
        // Even a change of nothing makes the analyzer check again what it knows.
        if changed {
            db.apply_change(change);
        }
    });
    log::debug!("event=rust_facts_bodies_blanked files={} elapsed_ms={}", left_out.files.len(), started.elapsed().as_millis());
    left_out
}

fn encode(over: &[Over]) -> String {
    let rows: Vec<(u32, u64, u64, u64)> = over.iter().map(|body| (body.start, body.ints, body.ops, body.closures)).collect();
    serde_json::json!(rows).to_string()
}

pub(super) fn decode(text: &str) -> Option<Vec<Over>> {
    let rows: Vec<(u32, u64, u64, u64)> = serde_json::from_str(text).ok()?;
    Some(rows.into_iter().map(|(start, ints, ops, closures)| Over { start, ints, ops, closures }).collect())
}

struct Counting<'a> {
    tests: Tests<'a>,
    db: &'a RootDatabase,
    files: &'a BTreeMap<String, FileId>,
}

impl Counting<'_> {
    /// The file at `path` and its text without the bodies of `over`.
    fn blanked(&self, path: &str, over: &[Over], left_out: &mut LeftOut) -> Option<(FileId, String)> {
        let file = *self.files.get(path)?;
        let sema = self.tests.sema;
        let tree = sema.parse(sema.attach_first_edition_opt(file)?);
        let original = self.db.file_text(file).text(self.db).to_string();
        let items: Vec<(SyntaxNode, Over)> = tree.syntax().descendants().filter_map(|node| Some((node.clone(), *over.iter().find(|body| is_at(&node, body.start))?))).collect();
        if items.is_empty() {
            return None;
        }
        let mut text = original.clone().into_bytes();
        for (item, Over { ints, ops, closures, .. }) in &items {
            let line = 1 + original[..usize::from(item.text_range().start())].matches('\n').count();
            log::info!("event=rust_facts_body_left_out path={path} line={line} literals={ints} operations={ops} closures={closures}");
            self.leave_out((path, file), item, &mut text, left_out);
        }
        // Only whole tokens are blanked, so the text is still one.
        Some((file, String::from_utf8(text).ok()?))
    }

    /// How many bodies of the items at `starts` were counted, and those over the limit.
    fn count(&self, tree: &ast::SourceFile, starts: &[u32]) -> (usize, Vec<Over>) {
        let items = tree.syntax().descendants().filter(|node| starts.iter().any(|start| is_at(node, *start)));
        let (mut bodies, mut over) = (0, Vec::new());
        for (item, body) in items.filter_map(|item| Some((item.clone(), self.body_of(&item)?))) {
            bodies += 1;
            over.extend(self.over(&item, body));
        }
        (bodies, over)
    }

    /// The counts of `body`, that of `item`, when they are over the limit.
    fn over(&self, item: &SyntaxNode, body: DefWithBodyId) -> Option<Over> {
        let body = Body::of(self.db, body);
        let (mut ints, mut ops, mut closures) = (0_u64, 0_u64, 0_u64);
        for (_, expression) in body.exprs() {
            match expression {
                Expr::Literal(Literal::Int(_, None) | Literal::Uint(_, None)) => ints += 1,
                Expr::BinaryOp { .. } => ops += 1,
                Expr::Closure { .. } => closures += 1,
                _ => {}
            }
        }
        weight::over(ints, ops, closures).then(|| Over { start: item.text_range().start().into(), ints, ops, closures })
    }

    /// The body of `item` as the analyzer knows it; none when the configuration leaves it out.
    fn body_of(&self, item: &SyntaxNode) -> Option<DefWithBodyId> {
        let sema = self.tests.sema;
        let definition = if let Some(function) = ast::Fn::cast(item.clone()) {
            hir::DefWithBody::from(sema.to_def(&function)?)
        } else if let Some(constant) = ast::Const::cast(item.clone()) {
            hir::DefWithBody::from(sema.to_def(&constant)?)
        } else {
            hir::DefWithBody::from(sema.to_def(&ast::Static::cast(item.clone())?)?)
        };
        DefWithBodyId::try_from(definition).ok()
    }

    /// Blanks the body of `item` in `text` and records what it mentions.
    fn leave_out(&self, (path, file): (&str, FileId), item: &SyntaxNode, text: &mut [u8], left_out: &mut LeftOut) {
        let Some(blank) = Blank::of(item) else { return };
        blank.write(text);
        let tests = self.tests.only(file, item);
        let mut names = BTreeSet::new();
        let entry = left_out.files.entry(file).or_default();
        blank.mentions(&mut names, &mut entry.comments);
        for included in blank.macro_calls().filter_map(|call| queries::included_path(&call, path)) {
            let mut found = BTreeSet::new();
            queries::hide_whole_file(self.tests.sema, self.files, &included, &mut found, &mut BTreeSet::new());
            left_out.included.extend(found.iter().cloned());
            names.extend(found);
        }
        entry.ranges.extend(without(item.text_range(), &blank.items));
        if tests { entry.tests.extend(names) } else { entry.shipped.extend(names) }
    }
}

/// What would count by name if the body of `item` were left out.
pub(super) fn mentioned(item: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if let Some(blank) = Blank::of(item) {
        blank.mentions(&mut names, &mut String::new());
    }
    names
}

/// Whether the function, constant or static `node` starts at `start`.
fn is_at(node: &SyntaxNode, start: u32) -> bool {
    matches!(node.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC) && u32::from(node.text_range().start()) == start
}

/// What of one item is blanked.
struct Blank {
    /// The inside of the braces of the body, or the whole value of a constant that is no block.
    inside: TextRange,
    /// The node whose text `inside` is.
    root: SyntaxNode,
    block: bool,
    /// The items the body declares, which stay.
    items: Vec<TextRange>,
    /// The braces of the blocks around those, which stay too.
    braces: Vec<TextRange>,
}

impl Blank {
    fn of(item: &SyntaxNode) -> Option<Self> {
        let value = match ast::Fn::cast(item.clone()) {
            Some(function) => ast::Expr::BlockExpr(function.body()?),
            None => ast::Const::cast(item.clone()).and_then(|item| item.body()).or_else(|| ast::Static::cast(item.clone())?.body())?,
        };
        let list = match &value {
            ast::Expr::BlockExpr(block) => block.stmt_list(),
            _ => None,
        };
        let (root, inside, block) = match list {
            Some(list) => {
                let inside = TextRange::new(list.l_curly_token()?.text_range().end(), list.r_curly_token()?.text_range().start());
                (list.syntax().clone(), inside, true)
            }
            None => (value.syntax().clone(), value.syntax().text_range(), false),
        };
        let mut blank = Self { inside, root, block, items: Vec::new(), braces: Vec::new() };
        blank.keep_items();
        Some(blank)
    }

    /// Finds the outermost items below `root`, and the braces of the blocks around each.
    fn keep_items(&mut self) {
        let mut walk = self.root.preorder();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(node) = event else { continue };
            if node == self.root || !ast::Item::can_cast(node.kind()) || ast::MacroCall::can_cast(node.kind()) {
                continue;
            }
            walk.skip_subtree();
            self.items.push(node.text_range());
            let lists = node.ancestors().take_while(|up| *up != self.root).filter_map(ast::StmtList::cast);
            let braces = lists.flat_map(|list| [list.l_curly_token(), list.r_curly_token()]).flatten();
            self.braces.extend(braces.map(|brace| brace.text_range()));
        }
    }

    fn kept(&self) -> impl Iterator<Item = &TextRange> {
        self.items.iter().chain(&self.braces)
    }

    fn is_blanked(&self, range: TextRange) -> bool {
        self.inside.contains_range(range) && !self.kept().any(|kept| kept.contains_range(range))
    }

    /// Makes every byte of the body that does not stay a space, lines aside, and writes the
    /// placeholder.
    fn write(&self, text: &mut [u8]) {
        let inside = usize::from(self.inside.start())..usize::from(self.inside.end());
        let mut free = vec![true; inside.len()];
        for kept in self.kept() {
            free[usize::from(kept.start()) - inside.start..usize::from(kept.end()) - inside.start].fill(false);
        }
        for (byte, free) in text[inside.clone()].iter_mut().zip(&mut free) {
            if *byte == b'\n' {
                *free = false;
            } else if *free {
                *byte = b' ';
            }
        }
        let after_kept = self.kept().map(|kept| usize::from(kept.end()) - inside.start).max().unwrap_or(0);
        if let Some((start, name)) = self.placeholder(&free, after_kept) {
            let start = inside.start + start;
            text[start..start + name.len()].copy_from_slice(name.as_bytes());
        }
    }

    /// Where in `free` the placeholder goes and as much of it as fits there. It is the value of a
    /// block, after all that stays, or stands at the start of another value.
    fn placeholder(&self, free: &[bool], after_kept: usize) -> Option<(usize, String)> {
        if !self.block {
            let start = free.iter().position(|free| *free)?;
            return Some((start, cut(free[start..].iter().take_while(|free| **free).count())));
        }
        if let Some(last) = free[after_kept..].iter().rposition(|free| *free) {
            let end = after_kept + last + 1;
            let room = free[after_kept..end].iter().rev().take_while(|free| **free).count();
            let name = cut(room);
            return Some((end - name.len(), name));
        }
        // An item ends the body: the value leaves by a `return` before it instead.
        let leaving = format!("return {PLACEHOLDER};");
        let start = free.windows(leaving.len()).position(|room| room.iter().all(|free| *free))?;
        Some((start, leaving))
    }

    fn tokens(&self) -> impl Iterator<Item = ra_ap_syntax::SyntaxToken> {
        self.root.descendants_with_tokens().filter_map(NodeOrToken::into_token).filter(|token| self.is_blanked(token.text_range()))
    }

    fn macro_calls(&self) -> impl Iterator<Item = ast::MacroCall> {
        self.root.descendants().filter(|node| self.is_blanked(node.text_range())).filter_map(ast::MacroCall::cast)
    }

    /// The names the blanked text mentions, and its comments.
    fn mentions(&self, names: &mut BTreeSet<String>, comments: &mut String) {
        for token in self.tokens() {
            match token.kind() {
                SyntaxKind::IDENT => {
                    names.insert(token.text().trim_start_matches("r#").to_owned());
                }
                SyntaxKind::STRING => names.extend(captured_names(token.text())),
                SyntaxKind::COMMENT => {
                    comments.push_str(token.text());
                    comments.push('\n');
                }
                _ => {}
            }
        }
        let attributes = self.root.descendants().filter(|node| ast::Attr::can_cast(node.kind()) && self.is_blanked(node.text_range()));
        names.extend(attributes.flat_map(|attribute| attribute_names::of(&attribute)));
        names.extend(self.macro_calls().flat_map(|call| queries::joined(call.syntax())));
    }
}

/// As much of the placeholder as `room` bytes hold; `_` in one byte.
fn cut(room: usize) -> String {
    if room == 1 { "_".to_owned() } else { PLACEHOLDER[..room.min(PLACEHOLDER.len())].to_owned() }
}

/// The bytes of `whole` that none of `parts`, which are in order, holds.
fn without(whole: TextRange, parts: &[TextRange]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = usize::from(whole.start());
    for part in parts {
        found.push(from..usize::from(part.start()));
        from = usize::from(part.end());
    }
    found.push(from..usize::from(whole.end()));
    found
}

#[cfg(test)]
mod tests;
