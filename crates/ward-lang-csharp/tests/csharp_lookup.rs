//! What the control-flow graphs of a C# file say about calls that leave their body (#1336): the
//! `ward:` marks of what its types declare and the annotations of its call sites.

use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, FlowSiteKind, SourceUnit};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::domain::flow::CSharpControlFlow;

fn graphs(source: &str) -> Vec<ControlFlowGraph> {
    let unit = SourceUnit::new("a.cs", AnalysisLanguage::CSharp, source).expect("unit");
    CSharpControlFlow.lower(&unit, &CSharpFrontend.parse(&unit).tree).graphs
}

fn marks(source: &str) -> Vec<String> {
    let mut found: Vec<String> = graphs(source).iter().map(|g| g.body().to_owned()).filter(|body| body.contains("#ward:")).collect();
    found.sort();
    found
}

/// `qualifier.name receiver | annotations` of each call, without `ward:lookup` and with the
/// receiver span cut to `at`.
fn calls(source: &str) -> Vec<String> {
    let graphs = graphs(source);
    let sites = graphs.iter().flat_map(|g| g.blocks()).flat_map(|b| &b.sites).filter(|s| s.kind == FlowSiteKind::Call);
    sites
        .map(|site| {
            assert_eq!(site.annotations.first().map(String::as_str), Some("ward:lookup"), "{}", site.name);
            let notes: Vec<&str> = site.annotations[1..].iter().map(|note| note.split_once("receiver:").map_or(note.as_str(), |_| "at")).collect();
            format!("{}.{} {} | {}", site.qualifier, site.name, site.receiver_type.as_deref().unwrap_or("-"), notes.join(" "))
        })
        .collect()
}

#[test]
fn every_member_of_a_partial_type_and_of_an_interface_is_marked_and_the_visible_ones_of_others() {
    let found = marks(
        "partial class A { Store a; class Inner { Store hidden; public Store shown; } }\n\
         class B : A { Store hidden; protected Store b; internal Repo P { get; set; } public int size; }\n\
         interface I { Store Make(); }",
    );
    assert_eq!(
        found,
        [
            "A#ward:member:a:Store",
            "A.Inner#ward:member:shown:Store",
            "B#ward:member:P:Repo",
            "B#ward:member:b:Store",
            "B#ward:super:A",
            "I#ward:returns:Make/0:Store",
        ]
    );
}

#[test]
fn a_method_is_marked_with_the_class_it_returns_and_an_extension_with_what_it_takes() {
    let found = marks(
        "static class Q {\n\
         Store One(int a) => null;\n\
         public async Task<Repo> Two() => null;\n\
         public ValueTask<Repo?> Three() => default;\n\
         public Task Four() => null;\n\
         public ValueTask Five() => default;\n\
         public void Six() { }\n\
         public static void Run(this string? text, int b) { }\n\
         public static void Load(this Store<int> store) { }\n\
         public static void Plain(string text) { } }",
    );
    assert_eq!(
        found,
        [
            "#ward:extension:Load/1:Q|Store",
            "#ward:extension:Run/2:Q|string",
            "Q#ward:returns:One/1:Store",
            "Q#ward:returns:Three/0:Repo",
            "Q#ward:returns:Two/0:Repo",
        ]
    );
}

#[test]
fn global_usings_of_a_type_are_marked() {
    let found = marks("global using static A.Shell;\nglobal using S = A.Store;\nusing static A.Other;\nusing T = A.Repo;\nglobal using A.B;\n");
    assert_eq!(found, ["#ward:static:Shell", "S#ward:alias:Store"]);
}

#[test]
fn a_call_that_may_leave_the_type_says_how_it_is_looked_up() {
    let found = calls(
        "using static A.Shell;\nusing Short = A.Store;\n\
         class C : B { Store typed;\n\
         void M(Store given) { Own(); Other(); this.Away(); base.Back(); typed.Go(); given.Go(); outer.Go(); this.later.Go(); Short.Go(); } \n\
         void Own() { } }",
    );
    assert_eq!(
        found,
        [
            ".Own C | ",
            ".Other - | ward:inherited ward:static:Shell",
            "this.Away - | ward:inherited",
            "base.Back - | ward:base",
            "typed.Go Store | ward:written:Store at",
            "given.Go Store | ward:written:Store at",
            "outer.Go - | ward:field:outer at",
            "this.later.Go - | ward:field:later at",
            "Short.Go Store | ward:field:Short ward:written:Store at",
        ]
    );
}

#[test]
fn a_receiver_that_a_call_returned_and_one_of_a_predefined_type_say_so() {
    let found = calls(
        "class C { async void M(Factory f, string text) {\n\
         var made = f.Create(); made.Go();\n\
         var awaited = await f.OpenAsync(1); awaited.Go();\n\
         var property = f.Create().Name; property.Go();\n\
         f.Create().Go();\n\
         text.Cut(); int size = 1; size.Cut(); } }",
    );
    let receivers: Vec<&String> = found.iter().filter(|call| call.contains(".Go ") || call.contains(".Cut ")).collect();
    assert_eq!(
        receivers,
        [
            "made.Go - | ward:returned:Factory#Create/0 at",
            "awaited.Go - | ward:returned:Factory#OpenAsync/1 at",
            "property.Go - | at",
            "f.Create().Go - | ward:returned:Factory#Create/0 at",
            "text.Cut - | ward:written:string at",
            "size.Cut - | ward:written:int at",
        ]
    );
}
