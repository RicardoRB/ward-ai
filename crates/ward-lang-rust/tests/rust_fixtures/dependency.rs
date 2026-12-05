//! The module links of Rust files, and the flow lowering over a shared scope analysis.
use ward_lang_rust::domain::dependency::{
    RustCrate, RustDependencyResolver, RustFileSummarizer, RustProjectLayout,
};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend};
use ward_frontend::infrastructure::rust::RustFrontend;

fn krate(name: &str, source_directory: &str) -> RustCrate {
    RustCrate { name: name.to_owned(), source_directory: source_directory.to_owned() }
}

fn specifiers(text: &str) -> Vec<String> {
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, text).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    RustFileSummarizer.summarize(&unit, &tree).imports.into_iter().map(|r| r.specifier).collect()
}

fn edges(files: &[(&str, &str)]) -> Vec<(String, String, String)> {
    let layout = RustProjectLayout::new(vec![krate("app", "src"), krate("core_lib", "core/src")]);
    let summaries: Vec<_> = files
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::Rust, *text).expect("unit");
            RustFileSummarizer.summarize(&unit, &RustFrontend.parse(&unit).tree)
        })
        .collect();
    RustDependencyResolver::new(layout)
        .resolve(&summaries)
        .into_iter()
        .map(|e| (e.from, e.to, e.reference.specifier))
        .collect()
}

#[test]
fn use_paths_and_module_declarations_are_written_from_the_file_module() {
    let found = specifiers(
        "mod a;\nuse a::Thing;\nuse std::{io::{self, Read}, fmt::*};\nmod tests { use super::*; use self::x::Y; }",
    );
    assert_eq!(found, ["self::a", "self::a::Thing", "std::io", "std::io::Read", "std::fmt", "self", "self::tests::x::Y"]);
    assert_eq!(specifiers("mod m { mod n { use super::super::super::Q; } }"), ["super::Q"]);
}

#[test]
fn a_path_resolves_to_the_deepest_module_a_file_defines() {
    let found = edges(&[
        ("src/lib.rs", "mod a;\nuse crate::a::b::Thing;\nuse core_lib::util::f;\nuse serde::Serialize;"),
        ("src/a/mod.rs", "use super::Other;\nuse self::b::G;"),
        ("src/a/b.rs", "use crate::a;"),
        ("core/src/util.rs", "use crate::missing::X;"),
        ("src/bin/tool/main.rs", "use app::a;\nuse crate::a;"),
    ]);
    let expected = [
        ("src/lib.rs", "src/a/mod.rs", "self::a"),
        ("src/lib.rs", "src/a/b.rs", "crate::a::b::Thing"),
        ("src/lib.rs", "core/src/util.rs", "core_lib::util::f"),
        ("src/a/mod.rs", "src/lib.rs", "super::Other"),
        ("src/a/mod.rs", "src/a/b.rs", "self::b::G"),
        ("src/a/b.rs", "src/a/mod.rs", "crate::a"),
        // A binary file has no module, but a path from a crate name needs none.
        ("src/bin/tool/main.rs", "src/a/mod.rs", "app::a"),
    ];
    let expected: Vec<_> =
        expected.iter().map(|(a, b, c)| ((*a).to_owned(), (*b).to_owned(), (*c).to_owned())).collect();
    assert_eq!(found, expected);
}

#[test]
fn two_files_of_one_module_link_to_the_smaller_path_and_super_above_the_root_links_nothing() {
    let found = edges(&[
        ("src/lib.rs", "use crate::x::A;\nuse super::B;"),
        ("src/x/mod.rs", ""),
        ("src/x.rs", ""),
    ]);
    assert_eq!(found, [("src/lib.rs".to_owned(), "src/x.rs".to_owned(), "crate::x::A".to_owned())]);
    assert_eq!(RustProjectLayout::default().module_of("src/lib.rs"), None);
}

// The flow lowering reads the scopes the scope rules built.
mod sharing {
    use ward_lang_rust::domain::flow::RustControlFlow;
    use ward_lang_rust::domain::scopes::scopes_of;
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
    use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ScopeAnalysis};
    use ward_analysis_api::domain::scope::UnitScopes;
    use ward_frontend::infrastructure::rust::RustFrontend;

    #[derive(Default)]
    struct Counting(AtomicUsize);

    impl ScopeAnalysis for Counting {
        fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Arc::new(scopes_of(tree))
        }

        fn builtins(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
            BTreeSet::new()
        }
    }

    #[test]
    fn a_shared_scope_analysis_gives_the_graphs_of_an_own_build() {
        let unit = SourceUnit::new("a.rs", AnalysisLanguage::Rust, "fn f(x: i32) -> i32 { let y = x; y }")
            .expect("unit");
        let tree = RustFrontend.parse(&unit).tree;
        let counting = Arc::new(Counting::default());
        let shared = RustControlFlow::sharing(counting.clone()).lower(&unit, &tree);
        let own = RustControlFlow::default().lower(&unit, &tree);
        assert_eq!(counting.0.load(Ordering::SeqCst), 1);
        assert_eq!(shared.graphs, own.graphs);
        assert_eq!(shared.graphs.len(), 1);
    }
}

#[test]
fn a_function_inside_a_function_is_a_graph_of_its_own() {
    use ward_analysis_api::domain::ir::render_control_flow;
    use ward_analysis_api::domain::port::ControlFlowLowering;
    use ward_lang_rust::domain::flow::RustControlFlow;
    let text = "fn outer() { fn inner() { let a = 1; } let b = 2; }";
    let unit = SourceUnit::new("a.rs", AnalysisLanguage::Rust, text).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    let graphs: Vec<String> =
        RustControlFlow::default().lower(&unit, &tree).graphs.iter().map(render_control_flow).collect();
    assert_eq!(graphs[0], "graph outer(0)\nB0 [letStatement@1] -> B1\n  w:b\nB1 [exit]\n");
}

#[test]
fn super_climbs_from_the_file_module_and_a_bin_file_at_the_root_is_a_module() {
    let found = edges(&[
        ("src/lib.rs", "mod bin;\nmod a;"),
        ("src/bin.rs", ""),
        ("src/a/mod.rs", ""),
        ("src/a/b.rs", "use super::c::X;"),
        ("src/a/c.rs", ""),
    ]);
    let pairs: Vec<(&str, &str)> = found.iter().map(|(from, to, _)| (from.as_str(), to.as_str())).collect();
    assert_eq!(
        pairs,
        [("src/lib.rs", "src/bin.rs"), ("src/lib.rs", "src/a/mod.rs"), ("src/a/b.rs", "src/a/c.rs")]
    );
}

#[test]
fn a_file_under_tests_is_exempt_only_from_the_test_rules() {
    use ward_analysis_api::domain::ir::Span;
    use ward_analysis_api::domain::port::FindingSuppression;
    use ward_lang_rust::domain::suppression::RustSuppression;
    let unit = SourceUnit::new("tests/it/x.rs", AnalysisLanguage::Rust, "fn f() {}").expect("unit");
    let declared = RustSuppression.read(&unit, &RustFrontend.parse(&unit).tree);
    assert!(declared.hides("ward:rust/unwrap-used", &Span::NOWHERE));
    assert!(!declared.hides("ward:rust/too-many-lines", &Span::NOWHERE));
}
