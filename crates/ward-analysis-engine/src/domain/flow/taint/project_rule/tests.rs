//! Each case compares the pass from the shared parts with the pass that marks and analyses every
//! method for the specification (`ProjectSummaries::alone`), and asserts what the case is about, so
//! that it fails when the reason a method is analysed again is left out.

use std::borrow::Cow;
use super::super::entry::{Halves, TaintEntry};
use super::super::fields;
use super::super::project_shared::ProjectShared;
use super::super::spec::TaintSpec;
use super::super::summary::{self, MethodSummary, ProjectSummaries};
use super::{candidates, matched};
use crate::domain::regex::JavaRegex;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, ControlFlowGraph, FlowEdge, FlowEdgeKind, FlowSite, FlowSiteKind, Span, SyntaxNode, VariableAccess,
};

fn span(start: usize, end: usize) -> Span {
    Span::new(1, start + 1, 1, end + 1, start, end).expect("span")
}

/// The body of a method: statements of one token each offset, in blocks that follow each other.
struct Body {
    name: String,
    blocks: Vec<(Vec<SyntaxNode>, Vec<VariableAccess>, Vec<FlowSite>)>,
    next: usize,
}

/// A statement being written: its tokens, and the accesses and sites over them.
struct Statement {
    from: usize,
    words: Vec<String>,
    accesses: Vec<VariableAccess>,
    sites: Vec<FlowSite>,
}

impl Statement {
    fn word(&mut self, word: &str) -> Span {
        let at = self.from + self.words.len();
        self.words.push(word.to_owned());
        span(at, at + 1)
    }

    fn access(&mut self, name: &str, kind: AccessKind) {
        let at = self.word(name);
        // One declaration for each name, so that a read sees the writes of its variable.
        let declared = 100_000 + name.bytes().fold(0, |sum, byte| (sum * 31 + usize::from(byte)) % 1_000_003);
        self.accesses.push(VariableAccess { name: name.into(), kind, span: at, declaration: span(declared, declared + 1) });
    }

    /// `callee(read)`, where `callee` is `name` or `receiver.name`; a receiver `lib` is the type of
    /// the methods of these graphs.
    fn call(&mut self, callee: &str, read: &[&str]) {
        let (receiver, name) = callee.split_once('.').unwrap_or(("", callee));
        let start = self.word(name).start_offset();
        self.word("(");
        let arguments: Vec<Span> = read
            .iter()
            .map(|value| {
                self.access(value, AccessKind::Read);
                self.accesses.last().expect("read").span
            })
            .collect();
        let end = self.word(")").end_offset();
        let mut site = site(FlowSiteKind::Call, name, receiver, span(start, end));
        site.receiver_type = (receiver == "lib").then(|| receiver.into());
        site.arguments = arguments.into();
        self.sites.push(site);
    }
}

fn site(kind: FlowSiteKind, name: &str, qualifier: &str, span: Span) -> FlowSite {
    FlowSite { kind, name: name.into(), qualifier: qualifier.into(), receiver_type: None, annotations: Default::default(), arguments: Default::default(), span }
}

impl Body {
    fn new(name: &str) -> Self {
        Self { name: name.to_owned(), blocks: vec![Default::default()], next: 0 }
    }

    fn state(mut self, write: impl FnOnce(&mut Statement)) -> Self {
        let mut statement = Statement { from: self.next, words: Vec::new(), accesses: Vec::new(), sites: Vec::new() };
        write(&mut statement);
        let tokens: Vec<SyntaxNode> = statement
            .words
            .iter()
            .zip(statement.from..)
            .map(|(word, at)| SyntaxNode { fields: [("text".to_owned(), word.clone())].into(), ..SyntaxNode::leaf("token", span(at, at + 1)) })
            .collect();
        self.next += statement.words.len() + 1;
        let kind = if statement.words.first().is_some_and(|word| word == "return") { "returnStatement" } else { "statement" };
        let node = SyntaxNode { children: tokens.into(), ..SyntaxNode::leaf(kind, span(statement.from, self.next - 1)) };
        let block = self.blocks.last_mut().expect("block");
        block.0.push(node);
        block.1.extend(statement.accesses);
        block.2.extend(statement.sites);
        self
    }

    /// Starts the block that follows the current one.
    fn then(mut self) -> Self {
        self.blocks.push(Default::default());
        self
    }

    fn parameter(self, name: &str) -> Self {
        self.state(|statement| {
            statement.access(name, AccessKind::Parameter);
            let at = statement.accesses[0].span;
            let mut parameter = site(FlowSiteKind::Parameter, name, "", at);
            parameter.annotations.push("#parameter".into());
            statement.sites.push(parameter);
        })
    }

    fn call(self, callee: &str, read: &[&str]) -> Self {
        self.state(|statement| statement.call(callee, read))
    }

    fn assign(self, variable: &str, callee: &str, read: &[&str]) -> Self {
        self.state(|statement| {
            statement.access(variable, AccessKind::Write);
            statement.word("=");
            statement.call(callee, read);
        })
    }

    fn returns(self, value: &str) -> Self {
        self.state(|statement| {
            statement.word("return");
            statement.access(value, AccessKind::Read);
            statement.word(";");
        })
    }

    /// A site with no argument over a statement of its own.
    fn mark(self, name: &str, qualifier: &str, annotations: &[&str]) -> Self {
        self.state(|statement| {
            let at = statement.word("mark");
            let mut marked = site(FlowSiteKind::Call, name, qualifier, at);
            marked.annotations = annotations.iter().map(|note| (*note).into()).collect();
            statement.sites.push(marked);
        })
    }

    fn graph(self) -> ControlFlowGraph {
        let count = self.blocks.len();
        let blocks: Vec<BasicBlock> = self
            .blocks
            .into_iter()
            .enumerate()
            .map(|(id, (nodes, accesses, sites))| {
                let mut block = BasicBlock::plain(id, nodes, vec![FlowEdge { target: id + 1, kind: FlowEdgeKind::Normal }]);
                block.accesses = accesses;
                block.sites = sites;
                block
            })
            .chain(std::iter::once(BasicBlock::plain(count, Vec::new(), Vec::new())))
            .collect();
        ControlFlowGraph::new(self.name, span(0, self.next + 1), blocks, 0, count).expect("graph")
    }
}

fn entry(kind: FlowSiteKind, name: &str) -> TaintEntry {
    TaintEntry::new(kind, name, None, None, Vec::new())
}

fn source(name: &str) -> TaintEntry {
    entry(FlowSiteKind::Call, name)
}

fn sink(name: &str) -> TaintEntry {
    TaintEntry::new(FlowSiteKind::Call, name, None, None, vec![0])
}

fn spec(sources: Vec<TaintEntry>, sinks: Vec<TaintEntry>) -> TaintSpec {
    TaintSpec::new(sources, sinks, Vec::new(), Vec::new())
}

/// The pass of each part of `spec` from shared parts, which gives what the pass alone gives.
fn agree(graphs: &[ControlFlowGraph], spec: &TaintSpec, flows: bool) -> ProjectSummaries {
    let shared = ProjectShared::of(graphs.to_vec());
    let mut found = None;
    for pass in spec.passes() {
        let kept = ProjectSummaries::shared(&shared, &pass, flows);
        assert_eq!(kept.difference(&ProjectSummaries::alone(graphs, &pass, flows)), None);
        found = Some(kept);
    }
    found.expect("a pass")
}

/// The summary of the method `key` among `graphs`.
fn summary<'p>(project: &'p ProjectSummaries, graphs: &[ControlFlowGraph], key: &str) -> Option<&'p MethodSummary> {
    let name = key.rsplit_once('/').map_or(key, |(name, _)| name);
    let graph = graphs.iter().find(|graph| graph.body().rsplit_once('(').is_some_and(|(found, _)| found == name)).expect("method");
    project.summary_of(key, graph).expect("known").as_ref()
}

fn returns_taint(project: &ProjectSummaries, graphs: &[ControlFlowGraph], key: &str) -> bool {
    summary(project, graphs, key).is_some_and(|summary| summary.returns_taint)
}

/// `lookup` returns a value only for a key of `knownNames`, whose keys `fill` writes from `seed()`,
/// and `read` returns the key that it checked the lookup of for null.
fn membership() -> Vec<ControlFlowGraph> {
    let lookup = Body::new("lib#lookup(1)")
        .parameter("key")
        .state(|statement| {
            statement.word("const");
            statement.access("known", AccessKind::Write);
            statement.word("=");
            statement.word("await");
            statement.call("lib.load", &[]);
            statement.word(";");
        })
        .state(|statement| {
            statement.access("known", AccessKind::Read);
            statement.word(".");
            statement.word("has");
            statement.word("(");
        })
        .returns("hit")
        .graph();
    let lookup = returning(&lookup, &["member", "known"], "key");
    let load = returning(&Body::new("lib#load(0)").returns("knownNames").graph(), &["collection"], "knownNames");
    let fill = Body::new("lib#fill(0)").assign("name", "seed", &[]).call("knownNames.set", &["name"]).graph();
    let read = Body::new("lib#read(0)")
        .assign("key", "input", &[])
        .assign("found", "lib.lookup", &["key"])
        .then()
        .mark("<null-checked>", "key", &["lookup", "found"])
        .returns("key")
        .graph();
    let main = Body::new("lib#main(0)").call("lib.read", &[]).call("lib.fill", &[]).graph();
    vec![lookup, load, fill, read, main]
}

/// `graph` with a `<returned>` site of `annotations` on each of its return statements.
fn returning(graph: &ControlFlowGraph, annotations: &[&str], qualifier: &str) -> ControlFlowGraph {
    let mut blocks = graph.blocks().to_vec();
    for block in &mut blocks {
        let returns: Vec<Span> = block.nodes.iter().filter(|node| node.kind == "returnStatement").map(|node| node.span).collect();
        for at in returns {
            let mut mark = site(FlowSiteKind::Call, "<returned>", qualifier, at);
            mark.annotations = annotations.iter().map(|note| (*note).into()).collect();
            block.sites.push(mark);
        }
    }
    ControlFlowGraph::new(graph.body(), graph.span(), blocks, graph.entry(), graph.exit()).expect("graph")
}

#[test]
fn a_check_that_a_membership_vouches_for_is_proved_again_for_the_entries_of_each_rule() {
    let graphs = membership();
    let clean = agree(&graphs, &spec(vec![source("input")], Vec::new()), false);
    assert!(!returns_taint(&clean, &graphs, "lib#read/0"), "the keys are the program's, so the checked key is one of them");
    let tainted = agree(&graphs, &spec(vec![source("input"), source("seed")], Vec::new()), false);
    assert!(returns_taint(&tainted, &graphs, "lib#read/0"), "this rule taints a key, so the check vouches for nothing");
}

#[test]
fn a_check_of_an_empty_listing_cleans_the_key_for_every_rule() {
    let list = Body::new("lib#list(1)").parameter("p").mark("<prefix-listing>", "p", &["names"]).returns("p").graph();
    let read = Body::new("lib#read(0)")
        .assign("key", "input", &[])
        .assign("data", "lib.list", &["key"])
        .then()
        .mark("<length-checked>", "key", &["list", "data", "names"])
        .returns("key")
        .graph();
    let graphs = vec![list, read, Body::new("lib#main(0)").call("lib.read", &[]).graph()];
    let found = agree(&graphs, &spec(vec![source("input")], Vec::new()), false);
    assert!(!returns_taint(&found, &graphs, "lib#read/0"));
}

#[test]
fn a_method_with_a_validated_return_is_analysed_again_for_a_rule_that_trusts_the_kind() {
    let local = Body::new("lib#local(1)").parameter("u").mark("<validated-return>", "u", &["host", "safe"]).returns("u").graph();
    let go = Body::new("lib#go(0)")
        .assign("u", "input", &[])
        .state(|statement| {
            statement.access("v", AccessKind::Write);
            statement.word("=");
            statement.access("u", AccessKind::Read);
            let read = statement.accesses[1].span;
            let mut used = site(FlowSiteKind::Validated, "host:local@0", "lib", read);
            used.receiver_type = Some("lib".into());
            used.arguments = vec![read].into();
            statement.sites.push(used);
        })
        .returns("v")
        .graph();
    let graphs = vec![local, go, Body::new("lib#main(0)").call("lib.go", &[]).call("lib.local", &["x"]).graph()];
    let mut trusting = spec(vec![source("input")], Vec::new());
    trusting.sanitizers.push(entry(FlowSiteKind::Validated, "host"));
    let trusted = agree(&graphs, &trusting, false);
    assert!(summary(&trusted, &graphs, "lib#local/1").is_some_and(|summary| !summary.validated.is_empty()));
    assert!(!returns_taint(&trusted, &graphs, "lib#go/0"));
    let other = agree(&graphs, &spec(vec![source("input")], Vec::new()), false);
    assert!(returns_taint(&other, &graphs, "lib#go/0"), "a rule that trusts no kind");
}

#[test]
fn the_places_hold_the_sites_that_the_marks_add() {
    let respond = Body::new("lib#respond(1)")
        .parameter("r")
        .state(|statement| {
            let at = statement.word("type");
            statement.sites.push(site(FlowSiteKind::ContentType, "text/plain", "r", at));
        })
        .graph();
    let show = Body::new("lib#show(1)").parameter("res").call("lib.respond", &["res"]).graph();
    let graphs = vec![respond, show, Body::new("lib#main(0)").call("lib.show", &["x"]).graph()];
    let shared = ProjectShared::of(graphs);
    let methods = shared.methods();
    let mut typed = TaintSpec::default();
    typed.sinks.push(entry(FlowSiteKind::ContentType, "text/plain"));
    let graph_at = |unit: usize| Cow::Borrowed(&methods.graphs[unit]);
    let found: BTreeSet<&str> = matched(&typed, &methods.places, &graph_at).iter().map(|place| methods.graphs[place.unit].body()).collect();
    assert_eq!(found, BTreeSet::from(["lib#respond(1)", "lib#show(1)"]), "the call of a typing method sets the type too");
}

#[test]
fn a_write_that_a_mark_makes_clean_holds_for_every_rule() {
    let guard = Body::new("lib#vet(1)").parameter("p").mark("<allow-listed>", "p", &[]).graph();
    let read = Body::new("lib#read(0)").assign("k", "input", &[]).call("lib.vet", &["k"]).returns("k").graph();
    let graphs = vec![guard, read, Body::new("lib#main(0)").call("lib.read", &[]).graph()];
    let found = agree(&graphs, &spec(vec![source("input")], Vec::new()), false);
    assert!(!returns_taint(&found, &graphs, "lib#read/0"));
}

#[test]
fn a_method_that_only_a_tainted_field_of_its_class_touches_is_analysed_again() {
    let store = Body::new("lib#store(0)")
        .assign("v", "input", &[])
        .state(|statement| {
            statement.word("this.f");
            statement.access("v", AccessKind::Read);
            let read = statement.accesses[0].span;
            let mut write = site(FlowSiteKind::MemberWrite, "f", "this", read);
            write.arguments = vec![read].into();
            statement.sites.push(write);
        })
        .graph();
    let get = Body::new("lib#get(0)")
        .state(|statement| {
            statement.access("v", AccessKind::Write);
            statement.word("=");
            let at = statement.word("this.f");
            statement.sites.push(site(FlowSiteKind::MemberRead, "f", "this", at));
        })
        .returns("v")
        .graph();
    let through = Body::new("lib#through(0)").assign("v", "lib.get", &[]).returns("v").graph();
    let graphs = vec![store, get, through, Body::new("lib#main(0)").call("lib.through", &[]).call("lib.store", &[]).graph()];
    let found = agree(&graphs, &spec(vec![source("input")], Vec::new()), true);
    assert!(returns_taint(&found, &graphs, "lib#get/0") && returns_taint(&found, &graphs, "lib#through/0"));
}

#[test]
fn a_call_that_an_entry_matches_loses_the_mark_and_one_on_another_receiver_keeps_it() {
    let help = Body::new("lib#help(1)").parameter("p").returns("p").graph();
    let run = |body: &str, callee: &str| Body::new(body).assign("v", "input", &[]).assign("w", callee, &["v"]).returns("w").graph();
    let graphs = vec![
        help,
        run("lib#known(0)", "svc.help"),
        run("lib#unknown(0)", "other.help"),
        Body::new("lib#main(0)").call("lib.known", &[]).call("lib.unknown", &[]).call("lib.help", &["x"]).graph(),
    ];
    let mut with_entry = spec(vec![source("input")], Vec::new());
    with_entry.propagators.push(TaintEntry::new(FlowSiteKind::Call, "help", None, Some("=svc".to_owned()), vec![0]));
    let found = agree(&graphs, &with_entry, false);
    let assumed = |key: &str| summary(&found, &graphs, key).expect("summary").return_assumptions.clone();
    assert!(assumed("lib#known/0").is_empty(), "an entry names the call");
    assert_eq!(assumed("lib#unknown/0"), ["the call other.help is not followed"]);
}

/// `lib#<name>(0)`, which returns what `callee` returns.
fn passing_on(name: &str, callee: &str) -> ControlFlowGraph {
    Body::new(&format!("lib#{name}(0)")).assign("v", callee, &[]).returns("v").graph()
}

#[test]
fn a_call_cycle_a_long_chain_and_an_ambiguous_method_give_what_each_rule_gives_alone() {
    let mut graphs = vec![passing_on("a", "lib.b"), passing_on("b", "lib.a"), passing_on("c", "lib.a")];
    graphs.extend((0..6).map(|at| passing_on(&format!("g{at}"), &format!("lib.g{}", at + 1))));
    graphs.push(passing_on("g6", "input"));
    graphs.extend([passing_on("twin", "input"), passing_on("twin", "other"), passing_on("uses", "lib.twin")]);
    graphs.push(Body::new("lib#main(0)").call("lib.c", &[]).call("lib.g0", &[]).call("lib.uses", &[]).graph());
    let found = agree(&graphs, &spec(vec![source("input")], Vec::new()), false);
    assert!(returns_taint(&found, &graphs, "lib#g6/0") && !returns_taint(&found, &graphs, "lib#g0/0"), "the rounds stop before the whole chain");
    let cycle = vec![passing_on("a", "lib.b"), Body::new("lib#b(0)").assign("v", "lib.a", &[]).assign("v", "input", &[]).returns("v").graph(), passing_on("c", "lib.a")];
    let mut cycle = cycle;
    cycle.push(Body::new("lib#main(0)").call("lib.c", &[]).graph());
    assert!(returns_taint(&agree(&cycle, &spec(vec![source("input")], Vec::new()), false), &cycle, "lib#c/0"));
}

#[test]
fn a_rule_that_takes_every_parameter_as_a_source_starts_from_its_own_rounds() {
    let flows = Body::new("lib#flows(1)").parameter("p").call("run", &["p"]).returns("p").graph();
    let outer = Body::new("lib#outer(1)").parameter("q").assign("v", "lib.flows", &["q"]).returns("v").graph();
    let graphs = vec![flows, outer, Body::new("lib#main(0)").call("lib.outer", &["x"]).graph()];
    let every = spec(vec![entry(FlowSiteKind::Parameter, "#parameter")], vec![sink("run")]);
    let found = agree(&graphs, &every, false);
    assert!(summary(&found, &graphs, "lib#outer/1").is_some_and(|summary| summary.sink_parameters.contains(&0)));
    let assumed = spec(vec![entry(FlowSiteKind::Parameter, "#parameter").assuming(vec!["any caller".to_owned()])], vec![sink("run")]);
    agree(&graphs, &assumed, false);
}

#[test]
fn a_rule_that_its_sanitizers_split_in_two_agrees_in_each_part() {
    let shown = Body::new("lib#shown(1)").parameter("p").assign("v", "escape", &["p"]).call("show", &["v"]).call("evaluate", &["v"]).graph();
    let graphs = vec![shown, Body::new("lib#main(0)").assign("v", "input", &[]).call("lib.shown", &["v"]).graph()];
    let mut markup = sink("show");
    markup.runs_code = false;
    let mut code = sink("evaluate");
    code.runs_code = true;
    let mut split = spec(vec![source("input")], vec![markup, code]);
    let mut escape = source("escape");
    escape.markup_only = true;
    split.sanitizers.push(escape);
    assert_eq!(split.passes().len(), 2);
    agree(&graphs, &split, false);
}

/// A small pseudo-random sequence (xorshift), the same for the same seed.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % bound as u64).expect("small")
    }

    fn pick<'a>(&mut self, values: &[&'a str]) -> &'a str {
        values[self.below(values.len())]
    }
}

/// The steps of a random body; a call names one of the methods `m0..count`.
fn random_body(random: &mut Random, name: &str, count: usize) -> Body {
    let mut body = Body::new(name).parameter("p").assign("a", "start", &["p"]);
    for _ in 0..1 + random.below(3) {
        let (one, two) = (random.pick(&["a", "b", "p"]), random.pick(&["a", "b", "p"]));
        let method = format!("lib.m{}", random.below(count));
        body = match random.below(10) {
            0 => body.assign(one, "input", &[]),
            1 => body.call("run", &[two]),
            2 => body.assign(one, "clean", &[two]),
            3 => body.assign(one, random.pick(&["svc.help", "other.help"]), &[two]),
            4 => body.state(|statement| {
                statement.access(two, AccessKind::Read);
                let read = statement.accesses[0].span;
                let mut write = site(FlowSiteKind::MemberWrite, "f", "this", read);
                write.arguments = vec![read].into();
                statement.sites.push(write);
            }),
            5 => body.state(|statement| {
                statement.access(one, AccessKind::Write);
                let at = statement.word("this.f");
                statement.sites.push(site(FlowSiteKind::MemberRead, "f", "this", at));
            }),
            6 => body.mark(random.pick(&["<validated-return>", "<allow-listed>"]), two, &["host", "safe"]),
            _ => body.assign(one, &method, &[two]),
        };
    }
    body.returns(random.pick(&["a", "b", "p"]))
}

fn random_spec(random: &mut Random) -> TaintSpec {
    let mut spec = TaintSpec::default();
    spec.sources.push(source(random.pick(&["input", "start", "missing"])));
    if random.below(3) == 0 {
        spec.sources.push(entry(FlowSiteKind::Parameter, "#parameter"));
    }
    if random.below(3) == 0 {
        spec.sources.push(source("in*"));
    }
    spec.sinks.push(sink(random.pick(&["run", "start", "help"])));
    if random.below(2) == 0 {
        spec.sanitizers.push(source(random.pick(&["clean", "help"])));
    }
    if random.below(3) == 0 {
        spec.sanitizers.push(entry(FlowSiteKind::Validated, "host"));
    }
    spec
}

/// One edit: a method removed, renamed or given another body, or a call redirected.
fn edit(random: &mut Random, methods: &mut Vec<ControlFlowGraph>, count: usize) {
    let at = random.below(methods.len());
    match random.below(4) {
        0 if methods.len() > 2 => {
            methods.remove(at);
        }
        1 => {
            let graph = &methods[at];
            let name = format!("lib#m{}(1)", random.below(count));
            methods[at] = ControlFlowGraph::new(name, graph.span(), graph.blocks().to_vec(), graph.entry(), graph.exit()).expect("graph");
        }
        _ => {
            let name = methods[at].body().to_owned();
            methods[at] = random_body(random, &name, count).graph();
        }
    }
}

#[test]
fn random_projects_and_edits_give_what_each_rule_gives_alone() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for _ in 0..150 {
        let count = 3 + random.below(5);
        let mut methods: Vec<ControlFlowGraph> = (0..count).map(|at| random_body(&mut random, &format!("lib#m{at}(1)"), count).graph()).collect();
        let main = (0..count).fold(Body::new("top#main(0)"), |main, at| main.call(&format!("lib.m{at}"), &["x"])).graph();
        for _ in 0..3 {
            let graphs: Vec<ControlFlowGraph> = methods.iter().chain([&main]).cloned().collect();
            let shared = ProjectShared::of(graphs.clone());
            let flows = random.below(2) == 0;
            for spec in [random_spec(&mut random), random_spec(&mut random)] {
                let kept = ProjectSummaries::shared(&shared, &spec, flows);
                assert_eq!(kept.difference(&ProjectSummaries::alone(&graphs, &spec, flows)), None, "{spec:?} flows={flows} {graphs:?}");
            }
            edit(&mut random, &mut methods, count);
        }
    }
}

/// A project whose `lib#relay` sends its parameter to the sink `run`: `app#from` passes it the
/// value that `value` writes in `v`, `app#other` has no source, and `top#main` calls `app#from`
/// only when `reached` says so.
fn relaying(value: impl Fn(Body) -> Body, more: Vec<ControlFlowGraph>, reached: bool) -> Vec<ControlFlowGraph> {
    let relay = Body::new("lib#relay(1)").parameter("p").call("run", &["p"]).graph();
    let from = value(Body::new("app#from(0)")).call("lib.relay", &["v"]).graph();
    let other = Body::new("app#other(0)").assign("v", "harmless", &[]).call("log", &["v"]).graph();
    let main = Body::new("top#main(0)").call(if reached { "app.from" } else { "nothing" }, &[]).call("app.other", &[]).graph();
    [relay, from, other, main].into_iter().chain(more).collect()
}

/// `v = <site>`, where `change` completes a site of `kind` named `name` on the qualifier.
fn written(kind: FlowSiteKind, name: &'static str, qualifier: &'static str, change: impl Fn(&mut FlowSite) + Copy) -> impl Fn(Body) -> Body + Copy {
    move |body| {
        body.state(|statement| {
            statement.access("v", AccessKind::Write);
            statement.word("=");
            let at = statement.word(name);
            let mut found = site(kind, name, qualifier, at);
            change(&mut found);
            statement.sites.push(found);
        })
    }
}

fn graph_of<'g>(graphs: &'g [ControlFlowGraph], body: &str) -> (usize, &'g ControlFlowGraph) {
    graphs.iter().enumerate().find(|(_, graph)| graph.body() == body).expect("graph")
}

/// Asserts that the pass gives the callers that reading every graph gives (`agree`), that
/// `app#from` passes `lib#relay` a value from `source`, and, for a rule that lists its own
/// sources, that the graphs read for them hold `app#from` and not `app#other`.
fn passes_to_relay(graphs: &[ControlFlowGraph], source: TaintEntry, listed: bool) {
    let found = agree(graphs, &spec(vec![source.clone()], vec![sink("run")]), true);
    let relay = graph_of(graphs, "lib#relay(1)").1;
    assert!(found.callers_of("lib#relay/1", relay).is_some_and(|passed| passed.contains_key(&0)), "{source:?}");
    if listed {
        let shared = ProjectShared::of(graphs.to_vec());
        let read = candidates::with_source(&shared, &spec(vec![source.clone()], Vec::new()), &BTreeSet::new());
        assert!(read.contains(&graph_of(graphs, "app#from(0)").0), "{source:?}");
        assert!(!read.contains(&graph_of(graphs, "app#other(0)").0), "{source:?}");
    }
}

fn each_reach(value: impl Fn(Body) -> Body + Copy, source: &TaintEntry) {
    for reached in [true, false] {
        passes_to_relay(&relaying(value, Vec::new(), reached), source.clone(), true);
    }
}

fn called(name: &str, receiver: Option<&str>, qualifier: Option<&str>) -> TaintEntry {
    TaintEntry::new(FlowSiteKind::Call, name, receiver.map(str::to_owned), qualifier.map(str::to_owned), Vec::new())
}

#[test]
fn the_graphs_of_a_call_source_are_read_by_name_receiver_qualifier_and_constructor() {
    let plain = |_: &mut FlowSite| {};
    each_reach(written(FlowSiteKind::Call, "input", "", plain), &source("input"));
    let typed = |site: &mut FlowSite| site.receiver_type = Some("Request".into());
    each_reach(written(FlowSiteKind::Call, "read", "req", typed), &called("read", Some("Request"), None));
    each_reach(written(FlowSiteKind::Call, "read", "req", plain), &called("read", None, Some("=req")));
    each_reach(written(FlowSiteKind::Call, "read", "ctx.request", plain), &called("read", None, Some("*request")));
    each_reach(written(FlowSiteKind::Call, "read", "ctx.request", plain), &called("read", None, Some("ctx")));
    // a constructor is a call by the name of its type
    each_reach(written(FlowSiteKind::Call, "Scanner", "", plain), &called("Scanner", None, Some("<none>")));
}

/// A site of `kind` and an entry that matches it. The match has no wildcard arm, so a new kind of
/// site needs a case here as in `candidates::add`.
fn kind_case(kind: FlowSiteKind) -> (&'static str, TaintEntry) {
    let named = |name: &'static str| (name, entry(kind, name));
    match kind {
        FlowSiteKind::Call => named("input"),
        FlowSiteKind::MemberRead => named("header"),
        FlowSiteKind::MemberWrite => named("body"),
        FlowSiteKind::QueryPart => named("part"),
        FlowSiteKind::ContentType => named("text"),
        FlowSiteKind::Validated => named("checked"),
        FlowSiteKind::Literal => ("secret", entry(FlowSiteKind::Literal, "literal")),
        FlowSiteKind::StringBuild => {
            let mut built = entry(FlowSiteKind::StringBuild, "string");
            built.pattern = Some(JavaRegex::new("select .*").expect("pattern"));
            ("select 1", built)
        }
        // a parameter is matched by its annotation, not by a site in a statement (see below)
        FlowSiteKind::Parameter => ("Body", entry(FlowSiteKind::Parameter, "Body")),
    }
}

#[test]
fn the_graphs_of_a_source_of_each_kind_of_site_are_read() {
    use FlowSiteKind::{Call, ContentType, Literal, MemberRead, MemberWrite, QueryPart, StringBuild, Validated};
    for kind in [Call, MemberRead, MemberWrite, QueryPart, ContentType, Validated, Literal, StringBuild] {
        let (name, source) = kind_case(kind);
        each_reach(written(kind, name, "", |_: &mut FlowSite| {}), &source);
    }
}

#[test]
fn the_graphs_of_a_prefix_source_are_read() {
    for kind in [FlowSiteKind::MemberRead, FlowSiteKind::MemberWrite, FlowSiteKind::Call] {
        each_reach(written(kind, "header", "", |_: &mut FlowSite| {}), &entry(kind, "head*"));
    }
}

#[test]
fn the_graphs_of_an_annotated_and_of_a_plain_parameter_source_are_read() {
    let annotated = |body: Body| {
        body.state(|statement| {
            statement.access("v", AccessKind::Parameter);
            let mut parameter = site(FlowSiteKind::Parameter, "v", "", statement.accesses[0].span);
            parameter.annotations.push("Body".into());
            parameter.annotations.push("#parameter".into());
            statement.sites.push(parameter);
        })
    };
    let other = |name: &str| entry(FlowSiteKind::Parameter, name);
    each_reach(annotated, &kind_case(FlowSiteKind::Parameter).1);
    // `app#other` has no parameter either
    each_reach(annotated, &other("#parameter"));
    let assumed = other("#parameter").assuming(vec!["any caller".to_owned()]);
    each_reach(annotated, &assumed);
}

#[test]
fn the_graphs_that_call_a_summarised_method_that_returns_a_source_are_read() {
    let fetch = passing_on("fetch", "input");
    for reached in [true, false] {
        let graphs = relaying(|body| body.assign("v", "lib.fetch", &[]), vec![fetch.clone()], reached);
        passes_to_relay(&graphs, source("input"), false);
        let shared = ProjectShared::of(graphs.clone());
        let methods = &shared.methods().methods;
        let summaries = BTreeMap::from([("lib#fetch/0".to_owned(), returning_taint())]);
        let derived = summary::derived(&spec(Vec::new(), Vec::new()), methods, &summaries);
        let read = candidates::with_source(&shared, &derived, &BTreeSet::new());
        assert!(read.contains(&graph_of(&graphs, "app#from(0)").0));
        assert!(!read.contains(&graph_of(&graphs, "app#other(0)").0));
    }
}

fn returning_taint() -> MethodSummary {
    MethodSummary {
        returns_taint: true,
        halves: Halves::Both,
        sink_parameters: BTreeSet::new(),
        clean_result: false,
        validated: BTreeMap::new(),
        return_assumptions: Vec::new(),
        sink_assumptions: Vec::new(),
    }
}

/// `target = input()` as `qualifier.f`.
fn storing(body: &str, qualifier: &'static str) -> ControlFlowGraph {
    Body::new(body)
        .assign("w", "input", &[])
        .state(|statement| {
            statement.word("f");
            statement.access("w", AccessKind::Read);
            let read = statement.accesses[0].span;
            let mut write = site(FlowSiteKind::MemberWrite, "f", qualifier, read);
            write.arguments = vec![read].into();
            statement.sites.push(write);
        })
        .graph()
}

/// Asserts that the graphs read for a tainted field of the class `owner` hold `app#from`, which
/// reads it, and not `app#other`.
fn reads_the_field_reader(graphs: &[ControlFlowGraph], owner: &str) {
    let shared = ProjectShared::of(graphs.to_vec());
    let tainted = BTreeMap::from([(owner.to_owned(), BTreeSet::from(["f".to_owned()]))]);
    let none = spec(Vec::new(), Vec::new());
    let widened = fields::of_every_class(&fields::with_statics(&none, &tainted), &tainted);
    let read = candidates::with_source(&shared, &widened, &BTreeSet::new());
    assert!(read.contains(&graph_of(graphs, "app#from(0)").0), "{owner}");
    assert!(!read.contains(&graph_of(graphs, "app#other(0)").0), "{owner}");
}

#[test]
fn the_graphs_that_read_a_tainted_field_of_their_class_or_of_another_are_read() {
    for reached in [true, false] {
        let own = relaying(written(FlowSiteKind::MemberRead, "f", "this", |_: &mut FlowSite| {}), vec![storing("app#store(0)", "this")], reached);
        passes_to_relay(&own, source("input"), false);
        let other = relaying(written(FlowSiteKind::MemberRead, "f", "Holder", |_: &mut FlowSite| {}), vec![storing("Holder#fill(0)", "Holder")], reached);
        passes_to_relay(&other, source("input"), false);
        reads_the_field_reader(&own, "app");
        reads_the_field_reader(&other, "Holder");
    }
}

#[test]
fn only_a_graph_that_the_marks_for_no_rule_change_is_marked_again() {
    let respond = Body::new("lib#respond(1)")
        .parameter("r")
        .state(|statement| {
            let at = statement.word("type");
            statement.sites.push(site(FlowSiteKind::ContentType, "text/plain", "r", at));
        })
        .graph();
    let help = Body::new("lib#help(0)").call("log", &[]).graph();
    // no graph calls these, so they are no reached method's
    let plain = Body::new("app#plain(0)").call("log", &[]).graph();
    let calling = Body::new("app#calling(0)").call("other.help", &[]).graph();
    let typed = Body::new("app#typed(1)").parameter("res").call("lib.respond", &["res"]).graph();
    let graphs = vec![respond, help, plain, calling, typed, Body::new("top#main(0)").call("lib.respond", &["x"]).call("lib.help", &[]).graph()];
    let shared = ProjectShared::of(graphs.clone());
    let every = shared.every();
    let at = |body: &str| graph_of(&graphs, body).0;
    assert!(every.is_unmarked(at("app#plain(0)")) && every.matches_as_marked(at("app#plain(0)")));
    assert!(!every.is_unmarked(at("app#calling(0)")), "its call is marked as not followed");
    assert!(every.matches_as_marked(at("app#calling(0)")), "which no entry matches it by");
    assert!(!every.is_unmarked(at("app#typed(1)")) && !every.matches_as_marked(at("app#typed(1)")), "the call of a typing method adds a site");
    // a rule whose entry matches the added site, the marked call or nothing gives what it gives alone
    let typing = spec(vec![source("input")], vec![entry(FlowSiteKind::ContentType, "text/plain"), sink("help")]);
    agree(&graphs, &typing, true);
}
