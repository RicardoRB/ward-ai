//! The C# summaries and namespace edges of the Java `CSharpDependencyTest`.

use ward_analysis_api::domain::ir::{AnalysisLanguage, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::domain::dependency::{CSharpFileSummarizer, CSharpNamespaceResolver};

fn summarize(path: &str, source: &str) -> FileSummary {
    let unit = SourceUnit::new(path, AnalysisLanguage::CSharp, source).expect("unit");
    CSharpFileSummarizer.summarize(&unit, &CSharpFrontend.parse(&unit).tree)
}

fn names(summary: &FileSummary) -> Vec<&str> {
    summary.exports.iter().map(|s| s.name.as_str()).collect()
}

#[test]
fn a_namespace_block_and_a_file_scoped_namespace_are_exports_and_nested_ones_are_joined() {
    let block = summarize("a.cs", "namespace Shop { namespace Domain { class A {} } }");
    let scoped = summarize("b.cs", "namespace Shop.Infra;\nclass B {}\n");
    assert_eq!(names(&block), ["Shop", "Shop.Domain"]);
    assert_eq!(names(&scoped), ["Shop.Infra"]);
    assert_eq!(block.declared, block.exports);
}

#[test]
fn every_using_of_a_namespace_is_an_import_but_an_alias_is_not() {
    let summary = summarize(
        "a.cs",
        "using System;\nusing static Shop.Util;\nusing Money = Shop.Money;\nglobal using Shop.Domain;\nusing G = System.Collections.Generic.List<int>;\nnamespace Shop.App;\nclass A {}\n",
    );
    let imports: Vec<&str> = summary.imports.iter().map(|r| r.specifier.as_str()).collect();
    assert_eq!(imports, ["System", "Shop.Util", "Shop.Domain"]);
}

#[test]
fn a_using_is_an_edge_to_the_other_files_of_the_namespace_and_a_static_using_resolves_by_prefix() {
    let edges = CSharpNamespaceResolver.resolve(&[
        summarize("App.cs", "using Shop.Domain;\nusing static Shop.Infra.Db;\nclass A {}"),
        summarize("D1.cs", "namespace Shop.Domain;\nclass D1 {}"),
        summarize("D2.cs", "namespace Shop.Domain;\nusing Shop.Domain;\nclass D2 {}"),
        summarize("Db.cs", "namespace Shop.Infra;\nclass Db {}"),
    ]);
    let shown: Vec<String> = edges.iter().map(|e| format!("{} -> {}", e.from, e.to)).collect();
    assert_eq!(shown, ["App.cs -> D1.cs", "App.cs -> D2.cs", "App.cs -> Db.cs", "D2.cs -> D1.cs"]);
}

#[test]
fn a_namespace_no_file_declares_is_no_edge() {
    assert!(CSharpNamespaceResolver.resolve(&[summarize("a.cs", "using System.Text;\nclass A {}")]).is_empty());
}

fn flows(files: &[(&str, &str)]) -> Vec<String> {
    let summaries: Vec<FileSummary> = files.iter().map(|(path, source)| summarize(path, source)).collect();
    let mut shown: Vec<String> = CSharpNamespaceResolver.flow_edges(&summaries).iter().map(|e| format!("{} -> {}", e.from, e.to)).collect();
    shown.sort();
    shown.dedup();
    shown
}

#[test]
fn a_file_links_to_the_types_and_the_extension_methods_it_names() {
    let found = flows(&[
        ("App.cs", "using Ns; class A { void M(string s) { Store.Run(); s.Archive(); s.Plain(); } }"),
        ("Store.cs", "namespace Ns; class Store {}"),
        ("Ext.cs", "namespace Ns; static class Queries { public static void Archive(this string s) {} public static void Plain(string s) {} }"),
    ]);
    assert_eq!(found, ["App.cs -> Ext.cs", "App.cs -> Store.cs"]);
}

#[test]
fn a_global_alias_and_a_global_static_using_link_every_file_that_can_use_them() {
    let shell = ("Shell.cs", "namespace Ns; static class Shell {}");
    let app = ("App.cs", "class A { void M() { Short.Go(); } }");
    let alias = flows(&[app, ("Usings.cs", "global using Short = Ns.Shell;"), shell]);
    assert_eq!(alias, ["App.cs -> Usings.cs", "Usings.cs -> Shell.cs"]);
    let imported = flows(&[app, ("Usings.cs", "global using static Ns.Shell;"), shell]);
    assert_eq!(imported, ["App.cs -> Usings.cs", "Shell.cs -> Usings.cs", "Usings.cs -> Shell.cs"]);
    let local = flows(&[app, ("Usings.cs", "using static Ns.Shell;"), shell]);
    assert!(local.iter().all(|edge| !edge.ends_with("-> Usings.cs")), "{local:?}");
    let namespace = flows(&[("App.cs", "class A { Shell s; }"), ("Usings.cs", "global using Ns;"), shell]);
    assert_eq!(namespace, ["App.cs -> Shell.cs"]);
}
