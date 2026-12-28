//! The work of the finders that place hits in the bytes of a file grows with its length, not with
//! the square of it. The work is counted, not timed.

use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_engine::domain::check::ScopeView;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::checks::{
    Hit, ambiguous_in_strings, implicit_concatenations, indented_form_feeds, long_doc_lines,
    non_imperative_summaries, redefinitions, redundant_backslashes,
};
use ward_lang_python::domain::places::{Places, Steps};
use ward_lang_python::domain::scopes::PythonScopes;

/// The functions of the short file; the long one has four times as many.
const FUNCTIONS: usize = 60;

/// One function with a place for each finder; `e` and `a` are the letters of its strings.
fn function(at: usize, e: char, a: char) -> String {
    format!(
        "def f_{at}(a):\n    \"\"\"Gets the value of a summary that is longer than the limit.\"\"\"\n    \
         x = \"{e}\" \\\n        \"b\"\n    y = (1, \\\n         2)\n    z = \"v{a}r\"\n  \u{c}\n    return x, y, z\n\
         @register\ndef g_{at}():\n    pass\ndef g_{at}():\n    pass\nimport os\nimport os\n"
    )
}

/// The file has other letters than ASCII ones, so that its places take work to find.
fn parsed(functions: usize, e: char, a: char) -> (SourceUnit, SyntaxNode) {
    let source = (0..functions).map(|at| function(at, e, a)).collect::<String>() + "# é\n";
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, &source).expect("unit");
    let tree = PythonFrontend.parse(&unit).tree;
    (unit, tree)
}

type Finder = fn(&SyntaxNode, &SourceUnit, &Places<'_>) -> Vec<Hit>;

const FINDERS: [(&str, Finder); 6] = [
    ("implicit concatenation", implicit_concatenations),
    ("redundant backslash", redundant_backslashes),
    ("ambiguous character", |root, _, places| ambiguous_in_strings(root, places)),
    ("form feed", indented_form_feeds),
    ("long documentation line", |root, unit, places| long_doc_lines(root, unit, places, 40)),
    ("imperative mood", |root, _, places| non_imperative_summaries(root, places)),
];

fn steps_of(name: &str, find: Finder, functions: usize) -> (usize, usize) {
    // `redundant_backslash` reads offsets as bytes, so it sees only what no other letter precedes
    let (e, a) = if name == "redundant backslash" { ('e', 'a') } else { ('é', '\u{430}') };
    let (unit, tree) = parsed(functions, e, a);
    let places = Places::new(unit.text());
    let hits = find(&tree, &unit, &places).len();
    (hits, places.steps())
}

fn assert_linear(name: &str, short: (usize, usize), long: (usize, usize)) {
    assert!(short.0 >= FUNCTIONS, "{name}: {} hits", short.0);
    assert!(long.0 >= 4 * FUNCTIONS, "{name}: {} hits", long.0);
    assert!(long.1 * 2 <= short.1 * 9, "{name}: {} steps, then {} for four times the file", short.1, long.1);
}

#[test]
fn placing_hits_takes_work_in_the_length_of_the_file() {
    for (name, find) in FINDERS {
        assert_linear(name, steps_of(name, find, FUNCTIONS), steps_of(name, find, 4 * FUNCTIONS));
    }
}

fn redefinition_steps(functions: usize) -> (usize, usize) {
    let (unit, tree) = parsed(functions, 'é', 'a');
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis = Arc::new(PythonScopes::new(none));
    let view = ScopeView::new(analysis.analyze(&unit, &tree), analysis);
    let steps = Steps::default();
    let hits = redefinitions(&tree, &view, &steps).len();
    (hits, steps.count())
}

#[test]
fn redefinitions_take_work_in_the_length_of_the_file() {
    assert_linear("redefinition", redefinition_steps(FUNCTIONS), redefinition_steps(4 * FUNCTIONS));
}
