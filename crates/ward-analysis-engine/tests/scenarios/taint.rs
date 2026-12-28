//! Taint analysis over graphs written by hand: one body per function, the places of the calls and
//! variables found by their text in the source.
use ward_analysis_api::domain::ir::{
    AccessKind, BasicBlock, Confidence, ControlFlowGraph, FlowEdge, FlowEdgeKind, FlowSite,
    FlowSiteKind, Span, SyntaxNode, VariableAccess,
};
use ward_analysis_api::application::DigestHasher;
use ward_analysis_engine::domain::flow::taint::{
    FileShared, FileSurface, ProjectCalls, ProjectSummaries, TaintEntry, TaintFinding, TaintSpec, run, run_shared, uses,
};

/// The span of `needle` inside the first `context` of `src`.
fn at(src: &str, context: &str, needle: &str) -> Span {
    let start = src.find(context).expect("context") + context.find(needle).expect("needle");
    let end = start + needle.len();
    Span::new(1, start + 1, 1, end + 1, start, end).expect("span")
}

fn whole(src: &str, text: &str) -> Span {
    at(src, text, text)
}

fn node(kind: &str, span: Span, children: Vec<SyntaxNode>) -> SyntaxNode {
    SyntaxNode {
        kind: kind.to_owned().into(),
        span,
        fields: ward_analysis_api::domain::ir::Fields::default(),
        children: children.into(),
    }
}

fn token(text: &str, span: Span) -> SyntaxNode {
    let mut leaf = SyntaxNode::leaf("NAME", span);
    leaf.fields.insert("text", text.to_owned());
    leaf
}

fn access(name: &str, kind: AccessKind, span: Span, declaration: Span) -> VariableAccess {
    VariableAccess {
        name: name.into(),
        kind,
        span,
        declaration,
    }
}

fn call(name: &str, span: Span, arguments: Vec<Span>) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Call,
        name: name.into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: arguments.into(),
        span,
    }
}

/// A graph of one block that runs into an empty exit.
fn graph(
    body: &str,
    src: &str,
    nodes: Vec<SyntaxNode>,
    accesses: Vec<VariableAccess>,
    sites: Vec<FlowSite>,
) -> ControlFlowGraph {
    let entry = BasicBlock {
        id: 0,
        nodes: nodes.into(),
        successors: vec![FlowEdge {
            target: 1,
            kind: FlowEdgeKind::Normal,
        }],
        accesses,
        sites,
    };
    let exit = BasicBlock {
        id: 1,
        nodes: Vec::new().into(),
        successors: Vec::new(),
        accesses: Vec::new(),
        sites: Vec::new(),
    };
    let span = Span::new(1, 1, 1, src.len() + 1, 0, src.len()).expect("span");
    ControlFlowGraph::new(body, span, vec![entry, exit], 0, 1).expect("graph")
}

pub fn spec() -> TaintSpec {
    let entry = |name: &str, arguments: Vec<usize>| {
        TaintEntry::new(FlowSiteKind::Call, name, None, None, arguments)
    };
    TaintSpec::new(vec![entry("src", vec![])], vec![entry("sink", vec![0])], vec![entry("scrub", vec![])], Vec::new())
}

pub const DIRECT: &str = "x = src()\nsink(x)\n";

pub fn direct(src: &str) -> ControlFlowGraph {
    let target = at(src, "x = src()", "x");
    graph(
        "m#direct(0)",
        src,
        vec![
            node("expr_stmt", whole(src, "x = src()"), vec![]),
            node("expr_stmt", whole(src, "sink(x)"), vec![]),
        ],
        vec![
            access("x", AccessKind::Write, target, target),
            access("x", AccessKind::Read, at(src, "sink(x)", "x"), target),
        ],
        vec![
            call("src", whole(src, "src()"), vec![]),
            call("sink", whole(src, "sink(x)"), vec![at(src, "sink(x)", "x")]),
        ],
    )
}

#[test]
fn a_value_from_a_source_that_reaches_a_sink_is_a_finding() {
    let found = run(&[direct(DIRECT)], &[], &spec());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].source, "src");
    assert_eq!(found[0].sink.name, "sink");
    assert_eq!(found[0].confidence(), Confidence::Proven);
    assert_eq!(found[0].path.len(), 2);
}

#[test]
fn without_a_sink_nothing_is_found() {
    let mut quiet = spec();
    quiet.sinks.clear();
    assert!(run(&[direct(DIRECT)], &[], &quiet).is_empty());
}

#[test]
fn a_return_of_a_source_makes_the_function_a_source_for_its_callers() {
    let src = "return src()\nsink(helper())\n";
    let helper = graph(
        "m#helper(0)",
        src,
        vec![node(
            "returnStatement",
            whole(src, "return src()"),
            vec![
                token("return", at(src, "return", "return")),
                token("src()", whole(src, "src()")),
            ],
        )],
        vec![],
        vec![call("src", whole(src, "src()"), vec![])],
    );
    let caller = graph(
        "m#caller(0)",
        src,
        vec![node("expr_stmt", whole(src, "sink(helper())"), vec![])],
        vec![],
        vec![
            call("helper", whole(src, "helper()"), vec![]),
            call(
                "sink",
                whole(src, "sink(helper())"),
                vec![whole(src, "helper()")],
            ),
        ],
    );
    let found = run(&[helper, caller], &[], &spec());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].source, "helper");
}

/// `<name>`, which assigns `src()` to `x` and passes it to `put_site`; `src` holds `x = src()` and
/// `put(x)` in that order.
fn tainted_put_caller(name: &str, src: &str, put_site: FlowSite) -> ControlFlowGraph {
    let target = at(src, "x = src()", "x");
    graph(
        name,
        src,
        vec![
            node("expr_stmt", whole(src, "x = src()"), vec![]),
            node("expr_stmt", whole(src, "put(x)"), vec![]),
        ],
        vec![
            access("x", AccessKind::Write, target, target),
            access("x", AccessKind::Read, at(src, "put(x)", "x"), target),
        ],
        vec![call("src", whole(src, "src()"), vec![]), put_site],
    )
}

#[test]
fn a_parameter_that_reaches_a_sink_makes_the_function_a_sink_for_its_callers() {
    let src = "def put(p): sink(p)\nx = src()\nput(x)\n";
    let declared = at(src, "def put(p)", "p");
    let put = graph(
        "m#put(1)",
        src,
        vec![node("expr_stmt", whole(src, "sink(p)"), vec![])],
        vec![
            access("p", AccessKind::Parameter, declared, declared),
            access("p", AccessKind::Read, at(src, "sink(p)", "p"), declared),
        ],
        vec![call(
            "sink",
            whole(src, "sink(p)"),
            vec![at(src, "sink(p)", "p")],
        )],
    );
    let caller = tainted_put_caller("m#caller(0)", src, call("put", whole(src, "put(x)"), vec![at(src, "put(x)", "x")]));
    let found = run(&[put, caller], &[], &spec());
    assert!(
        found.iter().any(|finding| finding.sink.name == "put"),
        "{found:?}"
    );
}

#[test]
fn a_function_whose_result_ignores_its_parameter_is_clean() {
    let src = "def clean(p): return 1\nx = clean(src())\nsink(x)\n";
    let declared = at(src, "def clean(p)", "p");
    let clean = graph(
        "m#clean(1)",
        src,
        vec![node(
            "returnStatement",
            whole(src, "return 1"),
            vec![
                token("return", at(src, "return 1", "return")),
                token("1", at(src, "return 1", "1")),
            ],
        )],
        vec![access("p", AccessKind::Parameter, declared, declared)],
        vec![],
    );
    let target = at(src, "x = clean", "x");
    let caller = graph(
        "m#caller(0)",
        src,
        vec![
            node("expr_stmt", whole(src, "x = clean(src())"), vec![]),
            node("expr_stmt", whole(src, "sink(x)"), vec![]),
        ],
        vec![
            access("x", AccessKind::Write, target, target),
            access("x", AccessKind::Read, at(src, "sink(x)", "x"), target),
        ],
        vec![
            call("src", whole(src, "src()"), vec![]),
            call(
                "clean",
                whole(src, "clean(src())"),
                vec![whole(src, "src()")],
            ),
            call("sink", whole(src, "sink(x)"), vec![at(src, "sink(x)", "x")]),
        ],
    );
    assert!(run(&[clean, caller], &[], &spec()).is_empty());
}

#[test]
fn the_uses_of_a_source_are_its_origins_and_the_reads_of_its_variables() {
    let found = uses::of(&[direct(DIRECT)], &spec(), &[], None);
    assert_eq!(found.origins.len(), 1);
    assert!(!found.origins[0].derived);
    assert_eq!(found.reads.len(), 1);
    assert_eq!(found.reads[0].origin, found.origins[0].site.span);
}

#[test]
fn only_the_chosen_call_is_an_origin() {
    let src = "x = src()\ny = src()\nsink(x)\n";
    let (x, y) = (at(src, "x = src()", "x"), at(src, "y = src()", "y"));
    let both = graph(
        "m#both(0)",
        src,
        vec![
            node("expr_stmt", whole(src, "x = src()"), vec![]),
            node("expr_stmt", whole(src, "y = src()"), vec![]),
        ],
        vec![
            access("x", AccessKind::Write, x, x),
            access("y", AccessKind::Write, y, y),
        ],
        vec![
            call("src", at(src, "x = src()", "src()"), vec![]),
            call("src", at(src, "y = src()", "src()"), vec![]),
        ],
    );
    let all = uses::of(std::slice::from_ref(&both), &spec(), &[], None);
    assert_eq!(all.origins.len(), 2);
    let chosen = at(src, "x = src()", "src()");
    let one = uses::of(&[both], &spec(), &[], Some(chosen));
    assert_eq!(one.origins.len(), 1);
    assert_eq!(one.origins[0].site.span, chosen);
}

#[test]
fn a_spec_combines_the_entries_of_each_file_in_order() {
    let joined = TaintSpec::combine(&[spec(), spec()]);
    assert_eq!(joined.sources.len(), 2);
    assert_eq!(joined.sinks.len(), 2);
}

#[test]
fn a_function_of_a_related_file_is_followed_by_the_module_that_names_it() {
    let put = put_in_lib();
    let src = "x = src()\nput(x)\n";
    let mut imported = call("put", whole(src, "put(x)"), vec![at(src, "put(x)", "x")]);
    imported.receiver_type = Some("lib".into());
    let caller = tainted_put_caller("app#caller(0)", src, imported);
    let found = run(std::slice::from_ref(&caller), &put, &spec());
    assert!(
        found.iter().any(|finding| finding.sink.name == "put"),
        "{found:?}"
    );
    assert!(run(&[caller], &[], &spec()).is_empty());
}

/// Following the calls of a file into many related methods reads the methods of each called name
/// only, so a long chain of related calls is followed in about linear time.
#[test]
fn a_long_chain_of_related_calls_is_followed_quickly() {
    let count = 8000;
    let related: Vec<ControlFlowGraph> = (0..count)
        .map(|index| {
            let src = format!("def g{index}(): g{}()\n", index + 1);
            let callee = format!("g{}()", index + 1);
            graph(
                &format!("lib#g{index}(0)"),
                &src,
                vec![node("expr_stmt", whole(&src, &callee), vec![])],
                Vec::new(),
                vec![call(&format!("g{}", index + 1), whole(&src, &callee), vec![])],
            )
        })
        .collect();
    let src = "g0()\n";
    let caller = graph(
        "app#caller(0)",
        src,
        vec![node("expr_stmt", whole(src, "g0()"), vec![])],
        Vec::new(),
        vec![call("g0", whole(src, "g0()"), vec![])],
    );
    let started = std::time::Instant::now();
    assert!(run(&[caller], &related, &spec()).is_empty());
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}

/// A function of a related file that returns what `callee` returns, the call resolved to the
/// module by its receiver type when `typed`.
fn returning(body: &str, callee: &str, typed: bool) -> ControlFlowGraph {
    let src = format!("return {callee}()\n");
    let text = format!("{callee}()");
    let mut site = call(callee, whole(&src, &text), vec![]);
    if typed {
        site.receiver_type = Some("lib".into());
    }
    graph(
        body,
        &src,
        vec![node(
            "returnStatement",
            whole(&src, &format!("return {text}")),
            vec![token("return", at(&src, "return", "return")), token(&text, whole(&src, &text))],
        )],
        vec![],
        vec![site],
    )
}

/// A summary that changes in one round reaches the callers of its method in the next, also when
/// the call is resolved by its receiver type, so a source three calls deep is still found.
#[test]
fn a_source_returned_three_typed_calls_deep_is_found_in_the_caller() {
    let related = [
        returning("lib#deep(0)", "src", false),
        returning("lib#middle(0)", "deep", true),
        returning("lib#top(0)", "middle", true),
    ];
    let caller = caller_of_top();
    let found = run(&caller, &related, &spec());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].source, "top");
    assert!(run(&caller, &related[1..], &spec()).is_empty(), "no source without the deepest function");
}

/// A file that calls `top()` of a related file and passes it to a sink; with `own_deep` it also
/// declares and calls its own `deep()`, which returns a source, else it only reads a source that
/// reaches nothing.
fn calling_top(own_deep: bool) -> Vec<ControlFlowGraph> {
    let src = "sink(top())\nsrc()\ndeep()\n";
    let mut top = call("top", whole(src, "top()"), vec![]);
    top.receiver_type = Some("lib".into());
    let mut sites = vec![top, call("sink", whole(src, "sink(top())"), vec![whole(src, "top()")])];
    sites.push(if own_deep { call("deep", at(src, "\ndeep()", "deep()"), vec![]) } else { call("src", at(src, "\nsrc()", "src()"), vec![]) });
    let caller = graph(
        "app#caller(0)",
        src,
        vec![node("expr_stmt", whole(src, "sink(top())"), vec![])],
        vec![],
        sites,
    );
    if own_deep {
        vec![caller, returning("app#deep(0)", "src", false)]
    } else {
        vec![caller]
    }
}

/// A related method takes the summary the project gives it, whatever the calling file declares:
/// `top()` returns `deep()`, and the project's summary of `top()` matches no `deep()`, since no
/// related method answers that call. A file that declares its own `deep()` computes the summary of
/// `top()` in its own context only without the project's summaries; with them its own `deep()` is
/// not followed from `top()`, and every file gets the same summary.
#[test]
fn a_related_method_takes_the_project_summary_whatever_the_calling_file_declares() {
    let related = [returning("lib#top(0)", "deep", false)];
    let with_deep = calling_top(true);
    let without = calling_top(false);
    let every: Vec<ControlFlowGraph> = related.iter().chain(&with_deep).chain(&without).cloned().collect();
    let project = ProjectSummaries::of(&every, &spec());
    let alone = run(&with_deep, &related, &spec());
    assert_eq!(alone.len(), 1, "in its own context, top() returns the file's deep(): {alone:?}");
    let found = run_shared(&with_deep, &related, &FileShared::default(), Some(&project), &spec());
    assert!(found.is_empty(), "the project's summary of top() holds: {found:?}");
    let found = run_shared(&without, &related, &FileShared::default(), Some(&project), &spec());
    assert!(found.is_empty(), "{found:?}");
}

/// A file takes the project's summaries of the methods it reaches in related files, computed once
/// for every method of the project, and finds what it finds computing them itself.
#[test]
fn a_file_finds_a_source_three_calls_deep_with_the_summaries_of_the_project() {
    let related = [
        returning("lib#deep(0)", "src", false),
        returning("lib#middle(0)", "deep", true),
        returning("lib#top(0)", "middle", true),
    ];
    let caller = caller_of_top();
    let own = caller;
    let every: Vec<ControlFlowGraph> = related.iter().chain(&own).cloned().collect();
    let project = ProjectSummaries::of(&every, &spec());
    assert_eq!(project.len(), 3, "every method that a file of the project calls has an entry");
    let found = run_shared(&own, &related, &FileShared::default(), Some(&project), &spec());
    assert_eq!(found, run(&own, &related, &spec()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].source, "top");
}

/// `deep()` returning `src()` after `indent`, which moves every place in its body.
fn deep_after(indent: &str) -> ControlFlowGraph {
    let src = format!("{indent}return src()\n");
    graph(
        "lib#deep(0)",
        &src,
        vec![node("returnStatement", whole(&src, "return src()"), vec![token("return", at(&src, "return", "return")), token("src()", whole(&src, "src()"))])],
        vec![],
        vec![call("src", whole(&src, "src()"), vec![])],
    )
}

/// `deep()` calling `src()` and returning a constant: the same calls, another summary.
fn deep_returning_a_constant() -> ControlFlowGraph {
    let src = "src()\nreturn 1\n";
    graph(
        "lib#deep(0)",
        src,
        vec![
            node("expr_stmt", whole(src, "src()"), vec![]),
            node("returnStatement", whole(src, "return 1"), vec![token("return", at(src, "return", "return")), token("1", at(src, "return 1", "1"))]),
        ],
        vec![],
        vec![call("src", whole(src, "src()"), vec![])],
    )
}

/// The related file of `lib#top() -> lib#middle() -> deep`, with `top` named `top`.
fn lib(deep: ControlFlowGraph, middle_calls: &str, top: &str) -> Vec<ControlFlowGraph> {
    vec![deep, returning("lib#middle(0)", middle_calls, true), returning(&format!("lib#{top}(0)"), "middle", true)]
}

/// `app#caller()` passing `top()` to a sink.
fn caller_of_top() -> Vec<ControlFlowGraph> {
    let src = "sink(top())\n";
    let mut top = call("top", whole(src, "top()"), vec![]);
    top.receiver_type = Some("lib".into());
    vec![graph(
        "app#caller(0)",
        src,
        vec![node("expr_stmt", whole(src, "sink(top())"), vec![])],
        vec![],
        vec![top, call("sink", whole(src, "sink(top())"), vec![whole(src, "top()")])],
    )]
}

/// The read surface of `related` in the project of `every`, as the cache key of a file that reads it
/// holds it (#1201).
fn surface(related: &[ControlFlowGraph], every: &[ControlFlowGraph], project: Option<&ProjectSummaries>) -> String {
    let surface = FileSurface::of(related, &ProjectCalls::of(every.iter()), |bytes| format!("{bytes:?}"));
    let mut hasher = DigestHasher::default();
    surface.write(&mut hasher);
    surface.write_rule(&spec(), project, &mut hasher);
    hasher.hex()
}

/// What the caller finds with the project's summaries, and the read surface of `related`.
fn read(related: &[ControlFlowGraph]) -> (Vec<TaintFinding>, String) {
    let own = caller_of_top();
    let every: Vec<ControlFlowGraph> = related.iter().chain(&own).cloned().collect();
    let project = ProjectSummaries::of(&every, &spec());
    (run_shared(&own, related, &FileShared::default(), Some(&project), &spec()), surface(related, &every, Some(&project)))
}

/// An edit of a related body that changes no summary, no call and no signature leaves what a file
/// reads of it, and so its cache key, as it was.
#[test]
fn an_edit_of_a_related_body_that_keeps_its_summary_keeps_the_read_surface() {
    let base = read(&lib(deep_after(""), "deep", "top"));
    assert_eq!(base.0.len(), 1, "{:?}", base.0);
    assert_eq!(read(&lib(deep_after("  "), "deep", "top")), base);
}

/// Two overloads of one arity share a key, so no reader reaches either: an edit that moves them,
/// without changing what they declare, keeps the read surface.
#[test]
fn an_edit_that_moves_overloads_of_one_arity_keeps_the_read_surface() {
    let overloaded = |indent: &str| {
        let mut related = lib(deep_after(indent), "deep", "top");
        related.push(deep_after(indent));
        related
    };
    assert_eq!(read(&overloaded("")).1, read(&overloaded("  ")).1);
}

/// Every edit of the related file that changes what the caller finds changes the read surface: a
/// summary (with the same calls and signatures), a call and a signature. The summary edit changes
/// nothing else the surface holds, so leaving the project's summaries out of it fails here.
#[test]
fn every_related_edit_that_changes_the_findings_changes_the_read_surface() {
    let base = read(&lib(deep_after(""), "deep", "top"));
    for (edit, related) in [
        ("summary", lib(deep_returning_a_constant(), "deep", "top")),
        ("call", lib(deep_after(""), "other", "top")),
        ("signature", lib(deep_after(""), "deep", "first")),
    ] {
        let edited = read(&related);
        assert_ne!(edited.0, base.0, "the {edit} edit changes the findings");
        assert_ne!(edited.1, base.1, "the {edit} edit changes the read surface");
    }
}

/// `deep()` running `first()` and then `second()`, with `between` between the two statements.
fn deep_calling(first: &str, between: &str, second: &str) -> ControlFlowGraph {
    let src = format!("{first}()\n{between}{second}()\n");
    let statements = [first, second].map(|name| format!("{name}()"));
    graph(
        "lib#deep(0)",
        &src,
        statements.iter().map(|statement| node("expr_stmt", whole(&src, statement), vec![])).collect(),
        vec![],
        [first, second].into_iter().zip(&statements).map(|(name, statement)| call(name, whole(&src, statement), vec![])).collect(),
    )
}

/// `deep_after(lead)` as a method that starts after `lead`, as one does under a comment or
/// indented.
fn deep_moved(lead: &str) -> ControlFlowGraph {
    let deep = deep_after(lead);
    let end = deep.span().end_offset();
    let span = Span::new(1, lead.len() + 1, 1, end + 1, lead.len(), end).expect("span");
    ControlFlowGraph::new(deep.body(), span, deep.blocks().to_vec(), deep.entry(), deep.exit()).expect("graph")
}

/// A related method whose summary the project does not give is read whole: any edit of its body
/// changes the read surface, and an edit that only moves it keeps it.
#[test]
fn a_related_method_the_project_does_not_know_is_read_whole() {
    let surface_of = |deep: ControlFlowGraph| {
        // The file holds `deep()` alone, so an edit that moves it moves every graph of the file.
        let every: Vec<ControlFlowGraph> = lib(deep.clone(), "deep", "top").into_iter().chain(caller_of_top()).collect();
        surface(std::slice::from_ref(&deep), &every, None)
    };
    assert_ne!(surface_of(deep_after("")), surface_of(deep_returning_a_constant()), "a body edit");
    assert_eq!(surface_of(deep_moved("")), surface_of(deep_moved("  ")), "an indentation");
    assert_eq!(surface_of(deep_moved("")), surface_of(deep_moved("# a note\n")), "a comment above");
    let base = surface_of(deep_calling("open", "", "shut"));
    assert_eq!(base, surface_of(deep_calling("open", "# a note\n", "shut")), "a comment inside");
    assert_ne!(base, surface_of(deep_calling("shut", "", "open")), "two statements swapped");
}

/// The project's summary of a related method holds for the body it was made from only: a method of
/// the same key whose body sits elsewhere is not the project's, so it is read whole.
#[test]
fn a_summary_of_the_project_does_not_hold_for_a_body_that_moved() {
    let every = |related: &[ControlFlowGraph]| -> Vec<ControlFlowGraph> { related.iter().chain(&caller_of_top()).cloned().collect() };
    let base = lib(deep_after(""), "deep", "top");
    let moved = lib(deep_after("  "), "deep", "top");
    let project = ProjectSummaries::of(&every(&base), &spec());
    assert_ne!(surface(&moved, &every(&moved), Some(&project)), surface(&base, &every(&base), Some(&project)));
}

/// `lib#put(1)`, whose parameter reaches a sink.
fn put_in_lib() -> Vec<ControlFlowGraph> {
    let src = "def put(p): sink(p)\n";
    let declared = at(src, "def put(p)", "p");
    vec![graph(
        "lib#put(1)",
        src,
        vec![node("expr_stmt", whole(src, "sink(p)"), vec![])],
        vec![access("p", AccessKind::Parameter, declared, declared), access("p", AccessKind::Read, at(src, "sink(p)", "p"), declared)],
        vec![call("sink", whole(src, "sink(p)"), vec![at(src, "sink(p)", "p")])],
    )]
}

/// `app#<name>()`, which passes `src()` (or a constant) to `lib.put`.
fn caller_of_put(name: &str, tainted: bool) -> Vec<ControlFlowGraph> {
    let (src, first) = if tainted { ("x = src()\nput(x)\n", "x = src()") } else { ("x = 1\nput(x)\n", "x = 1") };
    let target = at(src, "x = ", "x");
    let mut put = call("put", whole(src, "put(x)"), vec![at(src, "put(x)", "x")]);
    put.receiver_type = Some("lib".into());
    let mut sites = vec![put];
    if tainted {
        sites.push(call("src", whole(src, "src()"), vec![]));
    }
    vec![graph(
        &format!("app#{name}(0)"),
        src,
        vec![node("expr_stmt", whole(src, first), vec![]), node("expr_stmt", whole(src, "put(x)"), vec![])],
        vec![access("x", AccessKind::Write, target, target), access("x", AccessKind::Read, at(src, "put(x)", "x"), target)],
        sites,
    )]
}

fn every(files: &[&[ControlFlowGraph]]) -> Vec<ControlFlowGraph> {
    files.iter().flat_map(|file| file.iter().cloned()).collect()
}

/// A project that follows flows lets the file of a method that reaches a sink report it for what
/// its callers pass: at the sink, from the caller's source. A project that does not follow flows,
/// and a caller that passes a constant, give no finding there.
#[test]
fn the_file_of_a_sink_method_reports_the_sink_for_what_its_callers_pass() {
    let (lib, tainted, constant) = (put_in_lib(), caller_of_put("caller", true), caller_of_put("caller", false));
    let following = ProjectSummaries::following(&every(&[&lib, &tainted]), &spec(), true);
    let found = run_shared(&lib, &[], &FileShared::default(), Some(&following), &spec());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].source.as_str(), found[0].sink.name.as_str(), found[0].argument), ("src", "sink", 0));
    assert_eq!(found[0].confidence(), Confidence::Proven);
    let plain = ProjectSummaries::of(&every(&[&lib, &tainted]), &spec());
    assert!(run_shared(&lib, &[], &FileShared::default(), Some(&plain), &spec()).is_empty(), "not following flows");
    let fixed = ProjectSummaries::following(&every(&[&lib, &constant]), &spec(), true);
    assert!(run_shared(&lib, &[], &FileShared::default(), Some(&fixed), &spec()).is_empty(), "a constant");
    assert!(run_shared(&lib, &[], &FileShared::default(), None, &spec()).is_empty(), "no project");
}

/// What callers pass a method is part of what its file reads, and so of the key of its cached
/// outcome: another caller, or a caller that stops passing a tainted value, changes it.
#[test]
fn what_callers_pass_a_method_is_part_of_what_its_file_reads() {
    let lib = put_in_lib();
    let reads = |callers: &[ControlFlowGraph]| -> (bool, String) {
        let all = every(&[&lib, callers]);
        let project = ProjectSummaries::following(&all, &spec(), true);
        let surface = FileSurface::of(&lib, &ProjectCalls::of(all.iter()), |bytes| format!("{bytes:?}"));
        let mut hasher = DigestHasher::default();
        (surface.write_reads(&project, &mut hasher), hasher.hex())
    };
    let base = reads(&caller_of_put("caller", true));
    assert!(base.0);
    assert_ne!(reads(&caller_of_put("other", true)).1, base.1, "another caller");
    assert!(!reads(&caller_of_put("caller", false)).0, "a caller that passes a constant");
    let all = every(&[&lib, &caller_of_put("caller", true)]);
    let plain = ProjectSummaries::of(&all, &spec());
    let surface = FileSurface::of(&lib, &ProjectCalls::of(all.iter()), |bytes| format!("{bytes:?}"));
    assert!(!surface.write_reads(&plain, &mut DigestHasher::default()), "a project that does not follow flows");
}
