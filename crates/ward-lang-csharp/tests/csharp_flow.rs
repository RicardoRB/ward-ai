//! The scopes and control-flow graphs of the C# syntax fixtures equal the dumps of the Java
//! `CSharpScopeAnalysis` and `CSharpControlFlow` (`ScopeDump`, then `== <body>` and
//! `ControlFlowDump` for each graph).
//! Beyond Java, a receiver that is a member of the enclosing type has the type the member writes, and
//! a bare call of a method of that type has the type as its receiver.

use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_lang_csharp::domain::flow::CSharpControlFlow;
use ward_lang_csharp::domain::scopes::CSharpScopes;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn every_syntax_fixture_gives_the_java_scopes_and_graphs() {
    let sources = Path::new(ROOT).join("../ward-frontend/src/test/resources/csharp");
    let mut names: Vec<String> = fs::read_dir(&sources)
        .expect("fixtures")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    assert_eq!(names.len(), 15);
    for name in names {
        let text = fs::read_to_string(sources.join(&name)).expect("fixture");
        let unit = SourceUnit::new(&name, AnalysisLanguage::CSharp, &text).expect("unit");
        let tree = CSharpFrontend.parse(&unit).tree;
        let mut actual = dump(&CSharpScopes::of(&tree));
        for graph in CSharpControlFlow.lower(&unit, &tree).graphs {
            actual.push_str(&format!("== {}\n{}", graph.body(), render_control_flow(&graph)));
        }
        let golden = Path::new(ROOT).join("tests/golden").join(format!("{name}.flow"));
        let expected = fs::read_to_string(golden).expect("golden");
        assert_eq!(actual, expected, "{name}");
    }
}
