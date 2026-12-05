//! Cycle search over a dependency graph: rings, slices and self references.
use ward_analysis_api::domain::ir::{DependencyEdge, Reference, Span};
use ward_analysis_engine::domain::graph::find_cycles;

fn edge(from: &str, to: &str) -> DependencyEdge {
    DependencyEdge {
        from: from.to_owned(),
        to: to.to_owned(),
        reference: Reference {
            specifier: to.to_owned(),
            span: Span::new(1, 1, 1, 2, 0, 1).expect("span"),
            type_checking: false,
        },
    }
}

fn own_slice(path: &str) -> Option<String> {
    Some(path.to_owned())
}

#[test]
fn a_two_file_ring_is_one_cycle_that_ends_where_it_starts() {
    let cycles = find_cycles(&[edge("a", "b"), edge("b", "a")], own_slice);
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].slices, vec!["a", "b", "a"]);
    assert_eq!(cycles[0].edges.len(), 2);
}

#[test]
fn a_chain_and_a_self_import_are_no_cycle() {
    let edges = [edge("a", "b"), edge("b", "c"), edge("c", "c")];
    assert!(find_cycles(&edges, own_slice).is_empty());
}

#[test]
fn files_of_one_slice_do_not_form_a_cycle_but_two_slices_do() {
    let slice = |path: &str| path.split('/').next().map(str::to_owned);
    let inside = [edge("x/a", "x/b"), edge("x/b", "x/a")];
    assert!(find_cycles(&inside, slice).is_empty());
    let across = [edge("x/a", "y/a"), edge("y/b", "x/b")];
    assert_eq!(find_cycles(&across, slice).len(), 1);
}

#[test]
fn a_file_without_a_slice_is_left_out() {
    let only_a = |path: &str| (path == "a").then(|| path.to_owned());
    assert!(find_cycles(&[edge("a", "b"), edge("b", "a")], only_a).is_empty());
}
