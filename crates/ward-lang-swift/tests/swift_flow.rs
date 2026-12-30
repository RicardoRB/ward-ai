//! The Swift control-flow lowering: the graphs of every syntax and rule fixture equal the Java
//! `ControlFlowDump`, and the scenarios of `SwiftBodyFlowTest`, `SwiftBranchFlowTest` and
//! `SwiftLoopFlowTest` read through the taint analysis.
//!
//! `golden/flow/syntax/<name>.flow` belongs to `ward-frontend/src/test/resources/swift` and
//! `golden/flow/rules/<rule>/<case>.flow` to `testdata/rules/swift`. Each holds
//! `== <body>` and the `ControlFlowDump` of every graph of `SwiftControlFlow`, the unit named
//! `m.swift`, as a throwaway Java test wrote them over the same sources.
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{
    AnalysisLanguage, ControlFlowGraph, FlowSite, FlowSiteKind, SourceUnit, render_control_flow,
};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_engine::domain::flow::taint::{TaintEntry, TaintSpec, run};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::domain::flow::SwiftControlFlow;

fn entry(kind: FlowSiteKind, name: &str, receiver: Option<&str>, arguments: Vec<usize>) -> TaintEntry {
    TaintEntry::new(kind, name, receiver.map(str::to_owned), None, arguments)
}

fn spec() -> TaintSpec {
    TaintSpec::new(
        vec![entry(FlowSiteKind::Call, "src", None, vec![]), entry(FlowSiteKind::MemberRead, "tainted", None, vec![])],
        vec![entry(FlowSiteKind::Call, "sink", None, vec![0]), entry(FlowSiteKind::MemberWrite, "arguments", Some("Process"), vec![0])],
        vec![entry(FlowSiteKind::Call, "clean", None, vec![]), entry(FlowSiteKind::MemberRead, "safe", None, vec![])],
        Vec::new(),
    )
}

fn graphs(source: &str) -> Vec<ControlFlowGraph> {
    let unit = SourceUnit::new("Sample.swift", AnalysisLanguage::Swift, source).expect("unit");
    SwiftControlFlow::default().lower(&unit, &SwiftFrontend.parse(&unit).tree).graphs
}

fn names(source: &str) -> Vec<String> {
    graphs(source).iter().map(|graph| graph.body().to_owned()).collect()
}

fn graph(source: &str, name: &str) -> ControlFlowGraph {
    graphs(source).into_iter().find(|graph| graph.body() == name).expect("graph")
}

fn sites(source: &str) -> Vec<FlowSite> {
    graph(source, "C#f(1)").blocks().iter().flat_map(|block| block.sites.clone()).collect()
}

/// The findings in `func f(a: String)` of struct C, written as `body`.
fn count(body: &str) -> usize {
    run(&[graph(&format!("struct C {{\nfunc f(a: String) {{\n{body}\n}}\n}}\n"), "C#f(1)")], &[], &spec()).len()
}

/// The findings of the whole file, calls between its functions followed.
fn file(source: &str) -> usize {
    run(&graphs(source), &[], &spec()).len()
}

#[test]
fn bodies_are_named_by_owner_name_and_arity() {
    let source = "struct A {\nstruct B {\nfunc h() {}\n}\ninit(x: Int, y: Int) {}\n}\nextension Foo {\nfunc g(_ a: Int) {}\n}\nfunc top() {}\nprotocol P {\nfunc req()\n}\n";
    assert_eq!(names(source), ["A.B#h(0)", "A#init(2)", "Foo#g(1)", "top(0)"]);
}

#[test]
fn a_nested_function_is_a_body_of_its_own() {
    let source = "struct C {\nfunc f(a: String) {\nfunc inner() { sink(src()) }\ninner()\n}\n}\n";
    let mut found = names(source);
    found.sort();
    assert_eq!(found, ["C#f(1)", "C#inner(0)"]);
    assert_eq!(file(source), 1);
}

#[test]
fn values_flow_through_statements_closures_and_members() {
    assert_eq!(count("let ys = [a].map { _ in src() }\nsink(ys)"), 1);
    assert_eq!(count("let x = a.tainted\nsink(x)"), 1);
    assert_eq!(count("var x = src()\nx += \"!\"\nsink(x)"), 1);
    assert_eq!(count("let xs = [src()]\nlet y = xs[0]\nsink(y)"), 1);
    assert_eq!(count("var z = \"\"\nrun { z = src() }\nsink(z)"), 1);
}

#[test]
fn a_write_to_the_member_of_a_typed_local_is_a_sink() {
    assert_eq!(count("let p = Process()\np.arguments = [src()]"), 1);
    assert_eq!(count("let q = Other()\nq.arguments = [src()]"), 0);
    assert_eq!(count("var r: Process? = nil\nr?.arguments = [src()]"), 1);
    assert_eq!(file("struct C {\nfunc f(a: Process) {\na.arguments = [src()]\n}\n}\n"), 1);
}

#[test]
fn a_creation_is_named_with_its_first_label_and_a_shared_instance_names_its_type() {
    let created = sites("struct C {\nfunc f(a: String) {\nlet s = String(contentsOfFile: a)\nlet t = String(a)\n}\n}\n");
    let calls: Vec<&str> = created.iter().filter(|s| s.kind == FlowSiteKind::Call).map(|s| s.name.as_str()).collect();
    assert_eq!(calls, ["String(contentsOfFile:)", "String"]);
    let shared = sites("struct C {\nfunc f(a: String) {\nFileManager.default.contents(atPath: a)\nURLComponents(string: a)?.queryItems\n}\n}\n");
    let receivers: Vec<String> = shared
        .iter()
        .filter(|s| s.name == "contents" || s.name == "queryItems")
        .map(|s| s.receiver_type.as_deref().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(receivers, ["FileManager", "URLComponents"]);
}

#[test]
fn sanitizers_and_replacing_writes_end_the_flow() {
    assert_eq!(count("let x = src()\nsink(x)"), 1);
    assert_eq!(count("let x = src()\nsink(clean(x))"), 0);
    assert_eq!(count("let x = src().safe\nsink(x)"), 0);
    assert_eq!(count("var x = src()\nx = \"fixed\"\nsink(x)"), 0);
}

#[test]
fn branches_and_guards_carry_their_values() {
    assert_eq!(count("var x = \"\"\nif a.isEmpty { x = src() } else { x = \"k\" }\nsink(x)"), 1);
    assert_eq!(count("var x = \"\"\nif a.isEmpty { x = \"1\" } else if a == \"b\" { x = src() }\nsink(x)"), 1);
    assert_eq!(count("guard let v = Optional(src()) else { return }\nsink(v)"), 1);
    assert_eq!(count("guard !a.isEmpty, let v = Optional(src()) else { return }\nsink(v)"), 1);
}

#[test]
fn loops_switches_and_handlers_carry_their_values() {
    assert_eq!(count("var x = \"\"\nwhile x.isEmpty { x = src() }\nsink(x)"), 1);
    assert_eq!(count("var x = \"\"\nrepeat { x = src() } while x.isEmpty\nsink(x)"), 1);
    assert_eq!(count("for item in [src()] { sink(item) }"), 1);
    assert_eq!(
        count("var x = \"\"\nouter: for i in [1] {\nfor j in [2] { if j > i { break outer }\ncontinue outer }\nx = src() }\nsink(x)"),
        1
    );
    assert_eq!(count("var x = \"k\"\nswitch a {\ncase \"a\":\nx = src()\ncase \"b\":\nbreak\ndefault:\nx = \"d\"\n}\nsink(x)"), 1);
    assert_eq!(count("var x = src()\nswitch a {\ncase \"a\":\nx = \"k\"\ncase \"b\":\nx = \"j\"\n}\nsink(x)"), 1);
    assert_eq!(
        count("var x = \"\"\ndo {\nx = src()\ntry check()\n} catch let e as Failure {\nprint(e)\n} catch {\nprint(error)\n}\nsink(x)"),
        1
    );
    assert_eq!(count("if a.isEmpty { throw Failure() }\nsink(src())"), 1);
}

#[test]
fn calls_between_functions_of_a_file_are_followed() {
    assert_eq!(file("struct C {\nfunc make() -> String {\nreturn src()\n}\nfunc use() {\nsink(make())\n}\n}\n"), 1);
    assert_eq!(file("struct C {\nfunc show(_ v: String) {\nsink(v)\n}\nfunc use() {\nself.show(src())\n}\n}\n"), 1);
}

fn dumps(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("golden folder") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            dumps(&path, out);
        } else if path.extension().is_some_and(|e| e == "flow") {
            out.push(path);
        }
    }
}

fn dump_of(source: &str) -> String {
    let unit = SourceUnit::new("m.swift", AnalysisLanguage::Swift, source).expect("unit");
    SwiftControlFlow::default()
        .lower(&unit, &SwiftFrontend.parse(&unit).tree)
        .graphs
        .iter()
        .fold(String::new(), |mut dump, graph| {
            let _ = write!(dump, "== {}\n{}", graph.body(), render_control_flow(graph));
            dump
        })
        // the proofs of a value are Ward's own sites, which the Java graphs do not hold
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("  s:validated "))
        .collect()
}

#[test]
fn every_syntax_and_rule_fixture_gives_the_java_graphs() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let golden = manifest.join("tests/golden/flow");
    let sources = [
        (golden.join("syntax"), manifest.join("../ward-frontend/src/test/resources/swift")),
        (golden.join("rules"), manifest.join("../../testdata/rules/swift")),
    ];
    let (mut checked, mut graphs, mut different) = (0, 0, Vec::new());
    for (folder, root) in sources {
        let mut found = Vec::new();
        dumps(&folder, &mut found);
        for path in found {
            let relative = path.strip_prefix(&folder).expect("below golden").with_extension("swift");
            let expected = fs::read_to_string(&path).expect("golden");
            checked += 1;
            graphs += expected.lines().filter(|line| line.starts_with("== ")).count();
            if dump_of(&fs::read_to_string(root.join(&relative)).expect("source")) != expected {
                different.push(relative.display().to_string());
            }
        }
    }
    assert!(different.is_empty(), "{} of {checked} differ: {different:?}", different.len());
    assert_eq!(checked, 475);
    assert!(graphs > 0);
}

fn parameter_findings(source: &str) -> usize {
    let spec = TaintSpec::new(
        vec![entry(FlowSiteKind::Parameter, "#parameter", None, vec![])],
        vec![entry(FlowSiteKind::Call, "sink", None, vec![0])],
        Vec::new(),
        Vec::new(),
    );
    run(&[graph(source, "C#f(1)")], &[], &spec).len()
}

#[test]
fn a_parameter_that_is_not_a_request_is_a_source_for_a_specification_that_names_it() {
    assert_eq!(parameter_findings("struct C {\nfunc f(a: String) {\nsink(a)\n}\n}\n"), 1);
    assert_eq!(parameter_findings("struct C {\nfunc f(_ a: String) {\nsink(a)\n}\n}\n"), 1);
}

#[test]
fn a_request_object_and_an_unused_parameter_are_not_sources() {
    assert_eq!(parameter_findings("struct C {\nfunc f(req: Request) {\nsink(req)\n}\n}\n"), 0);
    assert_eq!(parameter_findings("struct C {\nfunc f(a: String) {\nsink(\"fixed\")\n}\n}\n"), 0);
}
