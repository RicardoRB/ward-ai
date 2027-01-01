//! Which built-in collection a receiver is proven to hold, read through the two checks that ask: a
//! loop of `append` is reported only on a proven list, and a tested `remove` only on a proven set.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ScopeAnalysis};
use ward_analysis_engine::domain::check::ScopeView;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::checks::{Hit, check_and_remove_from_set, manual_list_copy};
use ward_lang_python::domain::scopes::PythonScopes;

/// What the checks prove about a receiver.
#[derive(Debug, PartialEq, Eq)]
enum Held {
    List,
    Set,
    Unproven,
}

/// What the receiver of each `.probe()` line of the source holds, in source order. Such a line
/// stands for the two statements that the checks read, on that receiver.
fn probed(source: &str) -> Vec<Held> {
    let mut lines: Vec<String> = Vec::new();
    let mut probes = Vec::new();
    for line in source.lines() {
        let Some(receiver) = line.strip_suffix(".probe()") else {
            lines.push(line.to_owned());
            continue;
        };
        let name = receiver.trim_start();
        let indent = &receiver[..receiver.len() - name.len()];
        probes.push(lines.len() + 1);
        lines.push(format!("{indent}for row in items:"));
        lines.push(format!("{indent}    {name}.append(row)"));
        lines.push(format!("{indent}if item in {name}:"));
        lines.push(format!("{indent}    {name}.remove(item)"));
    }
    let text = lines.join("\n") + "\n";
    let tree = PythonFrontend::shape_text(&text).expect("parses");
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, text).expect("unit");
    let (lists, sets) = (starts(&manual_list_copy(&tree, &unit, &scopes(&unit, &tree))), starts(&check_and_remove_from_set(&tree, &unit)));
    let held = |line: usize| match (lists.contains(&line), sets.contains(&(line + 2))) {
        (true, false) => Held::List,
        (false, true) => Held::Set,
        (false, false) => Held::Unproven,
        (true, true) => panic!("line {line} is proven a list and a set"),
    };
    probes.into_iter().map(held).collect()
}

fn scopes(unit: &SourceUnit, tree: &SyntaxNode) -> ScopeView {
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis = Arc::new(PythonScopes::new(none));
    ScopeView::new(analysis.analyze(unit, tree), analysis)
}

fn starts(hits: &[Hit]) -> Vec<usize> {
    hits.iter().map(|hit| hit.span.start_line()).collect()
}

#[test]
fn a_function_reads_its_own_binding_before_the_module_one() {
    let source = "a = []\ndef f(a):\n    a.probe()\ndef g():\n    a.probe()\n";
    assert_eq!(probed(source), [Held::Unproven, Held::List]);
}

#[test]
fn a_method_does_not_read_the_names_of_its_class() {
    let source = "a = set()\nclass K:\n    a = []\n    a.probe()\n    def f(self):\n        a.probe()\n";
    assert_eq!(probed(source), [Held::List, Held::Set]);
}

#[test]
fn global_and_nonlocal_writes_count_for_the_outer_name() {
    let source = "a = []\ndef f():\n    global a\n    a = load()\ndef g():\n    b = set()\n    def h():\n        nonlocal b\n        b = []\n    b.probe()\na.probe()\n";
    assert_eq!(probed(source), [Held::Unproven, Held::Unproven]);
}

#[test]
fn in_place_assignments_and_del_keep_the_collection_and_other_bindings_lose_it() {
    let kept = "a = []\na += [1]\ndel a\na.probe()\n";
    assert_eq!(probed(kept), [Held::List]);
    for lost in ["for a in b:\n    pass\n", "with c as a:\n    pass\n", "a, d = c\n", "(a := c)\n", "import a\n", "def a():\n    pass\n", "match c:\n    case {\"k\": 1, **a}:\n        pass\n", "match c:\n    case [*a]:\n        pass\n"] {
        let source = format!("a = []\n{lost}a.probe()\n");
        assert_eq!(probed(&source), [Held::Unproven], "{lost}");
    }
}

#[test]
fn annotations_are_read_through_their_imports() {
    let source = "import typing as t\nfrom collections.abc import Set\ndef f(a: t.Optional[t.List[int]], b: set | None, c: Set, d: t.Union[set, list]):\n    a.probe()\n    b.probe()\n    c.probe()\n    d.probe()\n";
    assert_eq!(probed(source), [Held::List, Held::Set, Held::Unproven, Held::Unproven]);
}

#[test]
fn an_import_inside_a_function_does_not_replace_the_module_one() {
    let source = "from typing import List\ndef f(a: List):\n    a.probe()\ndef g():\n    from other import List\n";
    assert_eq!(probed(source), [Held::List]);
}

#[test]
fn an_import_inside_a_function_does_not_stand_for_the_module_one() {
    let source = "from other import List\ndef f(a: List):\n    a.probe()\ndef g():\n    from typing import List\n";
    assert_eq!(probed(source), [Held::Unproven]);
}

#[test]
fn imports_that_replace_each_other_must_agree() {
    let same = "try:\n    from typing import List\nexcept ImportError:\n    from typing_extensions import List\ndef f(a: List):\n    a.probe()\n";
    assert_eq!(probed(same), [Held::List]);
    let differing = "try:\n    from other import List\nexcept ImportError:\n    from typing import List\ndef f(a: List):\n    a.probe()\n";
    assert_eq!(probed(differing), [Held::Unproven]);
}

#[test]
fn a_star_import_may_replace_a_constructor() {
    let source = "from x import *\na = set()\nb = {1}\na.probe()\nb.probe()\n";
    assert_eq!(probed(source), [Held::Unproven, Held::Set]);
}
