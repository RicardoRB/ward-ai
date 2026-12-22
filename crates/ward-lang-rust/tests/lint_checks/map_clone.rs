//! `rust-map-clone` on parsed Rust code: a `map` over `iter()` that only clones or dereferences its own item.

use crate::support::reported;

const CHECK: &str = "rust-map-clone";

fn mapped(closure: &str) -> String {
    format!("fn f(v: Vec<u32>, w: Vec<u32>) -> Vec<u32> {{\n    v.iter().map({closure}).collect()\n}}\n")
}

#[test]
fn a_closure_that_dereferences_or_clones_its_own_item_is_reported() {
    assert_eq!(reported(CHECK, &mapped("|x| *x")), ["2:5"]);
    assert_eq!(reported(CHECK, &mapped("|x| x.clone()")), ["2:5"]);
}

#[test]
fn a_clone_function_without_a_closure_is_reported() {
    assert_eq!(reported(CHECK, &mapped("Clone::clone")).len(), 1);
    assert_eq!(reported(CHECK, &mapped("ToOwned::to_owned")).len(), 1);
}

#[test]
fn a_closure_that_reads_another_name_than_its_parameter_is_not_reported() {
    assert!(reported(CHECK, &mapped("|x| *w")).is_empty());
    assert!(reported(CHECK, &mapped("|x| w.clone()")).is_empty());
}

#[test]
fn an_item_that_is_a_reference_or_a_type_parameter_is_left_alone() {
    let refs = "fn f(v: Vec<&u32>) -> Vec<u32> {\n    v.iter().map(|x| *x).collect()\n}\n";
    assert!(reported(CHECK, refs).is_empty());
    let generic = "fn f<T: Clone>(v: Vec<T>) -> Vec<T> {\n    v.iter().map(|x| x.clone()).collect()\n}\n";
    assert!(reported(CHECK, generic).is_empty());
}
