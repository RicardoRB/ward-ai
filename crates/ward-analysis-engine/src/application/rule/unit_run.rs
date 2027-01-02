//! Runs the prepared rules over one unit, one after another or in groups on the workers.
use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use super::prepared::{PreparedRule, Support};
use super::related::Related;
use super::trees::UnitTree;
use super::unit_facts::UnitFacts;
use crate::domain::check::{FlowView, ScopeView, SharedWork, UnitViews};
use crate::domain::flow::RelatedGraphs;
use crate::domain::flow::taint::FileShared;
use crate::domain::reads::ReadLog;
#[cfg(any(test, feature = "verify-shared"))]
use super::related_reads::{ReadWatch, Verified, moved};
use crate::domain::rule::{
    CompiledRule, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatch,
};
use std::sync::Arc;
use std::thread::{Scope, ScopedJoinHandle};
use std::time::{Duration, Instant};
use ward_analysis_api::domain::ir::{AnalysisFinding, ControlFlowGraph, FindingDetail, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisFailed, FilePhase, FileWork, ScopeAnalysis, WorkLimit, time};
use ward_analysis_api::domain::scope::UnitScopes;

/// How many groups of the rules of one file each thread gets, so that a thread that finishes its
/// group early takes another.
const GROUPS_PER_THREAD: usize = 4;

/// The shortest lowering of a file that is logged.
const SLOW_LOWERING: Duration = Duration::from_millis(50);

/// The stack of the thread that works facts out ahead: that of the run's workers.
const STACK_BYTES: usize = 8 * 1024 * 1024;

/// What the rules run with, whatever the unit.
#[derive(Clone, Copy)]
pub(super) struct Running<'a> {
    pub(super) support: &'a Support,
    pub(super) prepared: &'a [PreparedRule],
    pub(super) file_work: &'a dyn FileWork,
    pub(super) related: &'a Related,
    /// Verify mode: told each read of a related file.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) watch: Option<&'a ReadWatch>,
}

/// The scopes and graphs of a unit, built once for every group of its rules.
#[derive(Clone)]
struct Built {
    scopes: Option<(Arc<UnitScopes>, Arc<dyn ScopeAnalysis>)>,
    flow: Option<(Vec<ControlFlowGraph>, RelatedGraphs, Arc<FileShared>)>,
}

/// A unit ready for the groups of its rules: the error or syntax finding of its parse, and, when it
/// parsed, its tree and, when a rule reads them, its scopes and graphs.
struct Ready<'a> {
    collector: RuleRunCollector,
    rules: Vec<&'a PreparedRule>,
    frontend: Option<&'a FrontendSupport>,
    root: Option<SyntaxNode>,
    built: Option<Built>,
    facts: UnitFacts<'a>,
}

impl<'a> Running<'a> {
    /// Runs every rule that covers `unit`, in rule order, over one tree and one collector. The flag
    /// says whether a check read the tree of a file the unit depends on.
    pub(super) fn unit(self, unit: &SourceUnit) -> (RuleRunCollector, bool) {
        let mut collector = RuleRunCollector::default();
        let Some(frontend) = self.support.get(&unit.language()) else {
            return (collector, false);
        };
        let rules = self.rules_of(unit);
        if rules.is_empty() {
            return (collector, false);
        }
        let mut tree = self.tree_of(unit);
        let Some(root) = self.parse(unit, frontend, &mut tree, &mut collector) else {
            return (collector, false);
        };
        let views = || self.views(unit, self.build(unit, root, frontend), frontend);
        let facts = UnitFacts::new(frontend.type_facts(), rules.iter().copied());
        let read = self.run((unit, root, frontend), (&rules, &facts), &views, &mut collector);
        (collector, read)
    }

    /// The outcome of each of `units`, in order, as [`Self::unit`] gives it, with the rules of each
    /// unit run in groups on the workers of `limit`. Each unit is parsed and lowered once; each
    /// group has its own shared work and related trees, and the groups of a unit share its type
    /// facts, which are worked ahead of them on a thread of their own from the parse of the unit on.
    pub(super) fn in_groups(self, units: &[&SourceUnit], limit: &WorkLimit) -> Vec<(RuleRunCollector, bool)> {
        std::thread::scope(|scope| {
            let (ready, ahead): (Vec<_>, Vec<_>) = limit.map(units, |unit| self.ready(unit, scope)).into_iter().unzip();
            let outcomes = run_groups(self, units, ready, limit);
            for work in ahead.into_iter().flatten() {
                if let Err(payload) = work.join() {
                    std::panic::resume_unwind(payload);
                }
            }
            outcomes
        })
    }

    /// The rules that cover `unit`, in rule order.
    fn rules_of(self, unit: &SourceUnit) -> Vec<&'a PreparedRule> {
        self.prepared.iter().filter(|rule| rule.rule.is_some() && rule.runnable.contains(&unit.language())).collect()
    }

    fn tree_of(self, unit: &SourceUnit) -> UnitTree {
        UnitTree::holding(self.related.parsed_trees.get(unit.path()).cloned())
    }

    fn parse<'t>(self, unit: &SourceUnit, frontend: &FrontendSupport, tree: &'t mut UnitTree, collector: &mut RuleRunCollector) -> Option<&'t SyntaxNode> {
        time(self.file_work, unit.path(), FilePhase::Parse, "parse", || {
            tree.get(unit, frontend, collector);
        });
        tree.get(unit, frontend, collector)
    }

    /// Parses `unit` and builds what its groups share, when a rule covers it. The second value is
    /// the thread of `scope` that works out its facts, started as soon as the unit is parsed.
    fn ready<'scope, 'env>(self, unit: &'env SourceUnit, scope: &'scope Scope<'scope, 'env>) -> (Ready<'a>, Option<ScopedJoinHandle<'scope, ()>>)
    where
        'a: 'env,
    {
        let rules = self.rules_of(unit);
        let frontend = self.support.get(&unit.language());
        let facts = UnitFacts::new(frontend.and_then(FrontendSupport::type_facts), rules.iter().copied());
        let mut ready = Ready { collector: RuleRunCollector::default(), rules, frontend, root: None, built: None, facts };
        let Some(frontend) = ready.frontend.filter(|_| !ready.rules.is_empty()) else { return (ready, None) };
        let mut tree = self.tree_of(unit);
        self.parse(unit, frontend, &mut tree, &mut ready.collector);
        ready.root = tree.into_tree();
        let ahead = ready.root.as_ref().and_then(|_| ready.facts.to_ask()).and_then(|(facts, kinds)| {
            let thread = std::thread::Builder::new().name("ward-facts-ahead".to_owned()).stack_size(STACK_BYTES);
            // Without the thread, the first rule that asks works the facts out.
            thread.spawn_scoped(scope, move || facts.work_ahead(unit, &kinds)).ok()
        });
        let read = ready.rules.iter().any(|rule| rule.rule.as_ref().is_some_and(|rule| reads_views(rule.definition().capability())));
        ready.built = ready.root.as_ref().filter(|_| read).map(|root| self.build(unit, root, frontend));
        (ready, ahead)
    }

    /// The outcome of `group`, some of the rules of the unit that `ready` holds.
    fn group(self, unit: &SourceUnit, ready: &Ready<'a>, group: &[&'a PreparedRule]) -> (RuleRunCollector, bool) {
        let mut collector = RuleRunCollector::default();
        let (Some(frontend), Some(root)) = (ready.frontend, ready.root.as_ref()) else { return (collector, false) };
        let views = || ready.built.as_ref().map_or_else(Default::default, |built| self.views(unit, built.clone(), frontend));
        let read = self.run((unit, root, frontend), (group, &ready.facts), &views, &mut collector);
        (collector, read)
    }

    /// Runs the rules of `group` over the parsed unit; `facts` are the type facts of every rule of
    /// the unit, asked together. `views` is asked for by the first rule that reads them. The flag
    /// says whether a check read the tree of a related file.
    fn run(self, parsed: (&SourceUnit, &SyntaxNode, &FrontendSupport), rules: (&[&'a PreparedRule], &UnitFacts<'a>), views: &dyn Fn() -> (UnitViews, ReadLog), collector: &mut RuleRunCollector) -> bool {
        let (unit, root, frontend) = parsed;
        let (group, facts) = rules;
        let mut seen: Option<(UnitViews, ReadLog)> = None;
        #[cfg(any(test, feature = "verify-shared"))]
        let mut verified = Verified::new(self.related, self.watch, unit);
        for rule in group {
            let Some(compiled) = &rule.rule else { continue };
            let id = compiled.definition().id();
            time(self.file_work, unit.path(), FilePhase::Analysis, id, || {
                let none = UnitViews::default();
                let read = reads_views(compiled.definition().capability()).then(|| &*seen.get_or_insert_with(views));
                // A place whose type is unknown gives no finding: partial type facts stay silent.
                let matching = |views: &UnitViews| {
                    if rule.need.is_none() {
                        compiled.matches_viewed(root, unit, views)
                    } else {
                        compiled.matches_typed_viewed(root, unit, &facts.of(unit, root, &rule.need), views)
                    }
                };
                let matches = matching(read.map_or(&none, |(views, _)| views));
                #[cfg(any(test, feature = "verify-shared"))]
                if let Some((_, log)) = read {
                    verified.check(compiled.definition(), log, (&matches, &|| matching(&moved(views().0))));
                }
                record(compiled.as_ref(), unit, root, matches, frontend, collector);
            });
        }
        seen.and_then(|(views, _)| views.flow).is_some_and(|flow| flow.files.read_a_tree())
    }

    /// The scopes and graphs of `unit` that its frontend provides.
    fn build(self, unit: &SourceUnit, root: &SyntaxNode, frontend: &FrontendSupport) -> Built {
        Built {
            scopes: frontend.scopes().map(|analysis| (analysis.analyze(unit, root), analysis.clone())),
            flow: frontend.flow().map(|lowering| {
                // The second lowering of the file; the first is that of the preparation.
                let started = Instant::now();
                let graphs = lowering.lower(unit, root).graphs;
                log_slow_lowering(unit, started.elapsed());
                let (around, taint) = self.related.of(unit.path(), &graphs);
                (graphs, around, Arc::new(taint))
            }),
        }
    }

    /// Views over `built`, with no related tree read and no work shared yet.
    fn views(self, unit: &SourceUnit, built: Built, frontend: &FrontendSupport) -> (UnitViews, ReadLog) {
        let log = ReadLog::default();
        let views = UnitViews {
            scopes: built.scopes.map(|(scopes, analysis)| ScopeView::new(scopes, analysis).logged(&log)),
            flow: built.flow.map(|(graphs, related, taint)| FlowView { graphs, related: related.logged(&log), files: self.related.files_of(unit.path()).logged(&log), taint }),
            work: SharedWork::default(),
            types: frontend.shared_type_facts(),
        };
        (views, log)
    }
}

/// Says how long lowering `unit` took when it is long enough to matter in the timeline of a check;
/// a line for every file would bury the other events.
fn log_slow_lowering(unit: &SourceUnit, took: Duration) {
    if took >= SLOW_LOWERING {
        log::debug!("event=unit-lowered path={} elapsed_ms={}", unit.path(), took.as_millis());
    }
}

/// Runs the rules of each of `units`, which `ready` holds, in groups on the workers of `limit`.
fn run_groups<'a>(running: Running<'a>, units: &[&SourceUnit], ready: Vec<Ready<'a>>, limit: &WorkLimit) -> Vec<(RuleRunCollector, bool)> {
    let groups: Vec<(usize, &[&PreparedRule])> = ready
        .iter()
        .enumerate()
        .filter(|(_, ready)| ready.root.is_some())
        .flat_map(|(at, ready)| ready.rules.chunks(group_size(ready.rules.len(), limit.threads())).map(move |group| (at, group)))
        .collect();
    log::debug!("event=rule-groups units={} groups={}", units.len(), groups.len());
    let ran = limit.map(&groups, |(at, group)| running.group(units[*at], &ready[*at], group));
    let at: Vec<usize> = groups.iter().map(|(at, _)| *at).collect();
    let mut outcomes: Vec<(RuleRunCollector, bool)> = ready.into_iter().map(|ready| (ready.collector, false)).collect();
    for (at, (collector, read)) in at.into_iter().zip(ran) {
        outcomes[at].0.add_all(collector);
        outcomes[at].1 |= read;
    }
    outcomes
}

/// How many of `rules` rules go in one group on `threads` threads.
fn group_size(rules: usize, threads: usize) -> usize {
    rules.div_ceil(threads * GROUPS_PER_THREAD).max(1)
}

fn record(
    rule: &dyn CompiledRule,
    unit: &SourceUnit,
    root: &SyntaxNode,
    matches: Result<Vec<RuleMatch>, AnalysisFailed>,
    frontend: &super::frontend::FrontendSupport,
    collector: &mut RuleRunCollector,
) {
    match matches {
        Ok(matches) => report(rule, unit, root, &matches, frontend, collector),
        Err(_) => {
            log::trace!("event=rule-failed rule={}", rule.definition().id());
            collector.record_error(RuleExecutionError {
                rule_id: Some(rule.definition().id().to_owned()),
                path: Some(unit.path().to_owned()),
                reason: "the rule could not run".to_owned(),
            });
        }
    }
}

/// Records the matches that the unit's own declarations do not hide, as findings of the rule.
fn report(
    rule: &dyn CompiledRule,
    unit: &SourceUnit,
    root: &SyntaxNode,
    matches: &[RuleMatch],
    frontend: &super::frontend::FrontendSupport,
    collector: &mut RuleRunCollector,
) {
    if matches.is_empty() {
        return;
    }
    let definition = rule.definition();
    let declared = frontend.suppression().read(unit, root);
    for found in matches {
        let hidden = found
            .span
            .as_ref()
            .is_some_and(|span| declared.hides(definition.id(), span));
        let test_code = found.span.as_ref().is_some_and(|span| declared.is_test_code(span));
        if test_code && rule.skips_test_code() {
            log::debug!("event=match_skipped_in_test_code rule={} file={}", definition.id(), unit.path());
            continue;
        }
        if !hidden && let Some(finding) = finding_of(definition, unit, found) {
            collector.finding(finding.with_test_code(test_code));
        }
    }
}

fn finding_of(
    definition: &RuleDefinition,
    unit: &SourceUnit,
    found: &RuleMatch,
) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: definition.id().to_owned(),
        severity: definition.severity(),
        message: found.message.clone(),
    };
    let position = found
        .span
        .as_ref()
        .map(|span| (span.start_line(), span.start_column()));
    AnalysisFinding::new(detail, Some(unit.path().to_owned()), position)
        .ok()
        .map(|finding| {
            finding.with_flow(
                found.path.clone(),
                found.confidence,
                found.assumptions.clone(),
            )
            .with_certainty(found.certainty)
            .with_target_needed(found.target_needed)
        })
}

/// Whether a rule of `capability` is given the views of a unit: a check of types may read the
/// scopes too.
fn reads_views(capability: RuleCapability) -> bool {
    matches!(
        capability,
        RuleCapability::Scopes | RuleCapability::Cfg | RuleCapability::Dataflow | RuleCapability::Taint | RuleCapability::Types
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_that_read_scopes_or_graphs_get_the_views() {
        for capability in [RuleCapability::Scopes, RuleCapability::Cfg, RuleCapability::Dataflow, RuleCapability::Taint, RuleCapability::Types] {
            assert!(reads_views(capability), "{capability:?}");
        }
        assert!(!reads_views(RuleCapability::Syntax));
    }

    #[test]
    fn the_rules_of_a_file_are_split_into_a_few_groups_for_each_thread() {
        assert_eq!(group_size(0, 4), 1);
        assert_eq!(group_size(5, 4), 1);
        assert_eq!(group_size(1455, 4), 91);
        assert_eq!(1455_usize.div_ceil(group_size(1455, 4)), 16);
    }
}
