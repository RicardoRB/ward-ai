//! The search for an enclosing node stops at the kinds of the boundary.
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::checks::{Boundary, ancestor_check};

fn names(kinds: &[&str]) -> BTreeSet<String> {
    kinds.iter().map(|kind| (*kind).to_owned()).collect()
}

#[test]
fn a_stop_at_the_root_has_no_node_below_it_to_enclose() {
    let boundary = Boundary { allowed: names(&["for_stmt"]), stop: names(&["file_input"]) };
    let find = ancestor_check(names(&["break_stmt"]), boundary, false, None, None);
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, "break\n").expect("unit");
    let tree = PythonFrontend.parse(&unit).tree;
    assert_eq!(find(&tree, &unit).len(), 1);
}
