//! `rust-type-complexity` on parsed Rust code: how the shape of a written type adds to its score, and which places
//! are scored. Each family of types is nested until the score first passes the limit.

use crate::support::{reported, sure};

const CHECK: &str = "rust-type-complexity";

/// How deep each family nests before its type is over the limit.
const PATHS: usize = 6;
const TUPLES: usize = 4;
const SLICES: usize = 6;
const ARRAYS: usize = 6;
const TRAIT_OBJECTS: usize = 3;
const FUNCTION_POINTERS: usize = 3;
const QUALIFIED_PATHS: usize = 3;
const INFERRED: usize = 7;
/// The references or pointers that, over a type of 210 or 211 points, reach 250 and pass it.
const REFERENCES_TO_THE_LIMIT: usize = 40;
const FAR_BEYOND: usize = 30;

fn nest(open: &str, close: &str, inner: &str, depth: usize) -> String {
    format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
}

fn over(ty: &str) -> bool {
    !reported(CHECK, &format!("fn f(x: {ty}) {{}}\n")).is_empty()
}

/// Asserts that the family is under the limit one level before `first` and over it at `first`.
fn boundary(name: &str, first: usize, make: &dyn Fn(usize) -> String) {
    assert!(!over(&make(first - 1)), "{name} at {}", first - 1);
    assert!(over(&make(first)), "{name} at {first}");
}

#[test]
fn nested_paths_add_ten_for_each_level_of_their_depth() {
    boundary("paths", PATHS, &|n| nest("Vec<", ">", "u8", n));
}

#[test]
fn nested_tuples_slices_arrays_and_qualified_paths_each_add_ten_for_each_level() {
    boundary("tuples", TUPLES, &|n| nest("(", ", u8)", "u8", n));
    boundary("slices", SLICES, &|n| nest("[", "]", "u8", n));
    boundary("arrays", ARRAYS, &|n| nest("[", "; 2]", "u8", n));
    boundary("qualified", QUALIFIED_PATHS, &|n| nest("<T as Tr>::Out<", ">", "u8", n));
}

#[test]
fn nested_trait_objects_with_or_without_a_second_bound_add_twenty_for_each_level() {
    boundary("dyn", TRAIT_OBJECTS, &|n| nest("Box<dyn Fn(", ")>", "u8", n));
    boundary("dyn trait", TRAIT_OBJECTS, &|n| nest("Box<dyn Tr<", ">>", "u8", n));
    boundary("dyn and send", TRAIT_OBJECTS, &|n| nest("Box<dyn Tr<", "> + Send>", "u8", n));
}

#[test]
fn a_trait_object_without_dyn_adds_nothing_of_its_own() {
    boundary("bare trait path", TRAIT_OBJECTS, &|n| nest("Box<Tr<", ">>", "u8", n));
}

#[test]
fn nested_function_pointers_add_fifty_for_each_level_unless_they_have_another_abi() {
    boundary("pointers", FUNCTION_POINTERS, &|n| nest("fn(", ")", "u8", n));
    assert!(!over(&nest("extern \"C\" fn(", ")", "u8", FAR_BEYOND)));
}

#[test]
fn the_paths_of_an_impl_type_add_nothing() {
    assert!(!over(&nest("impl Tr<", ">", "u8", FAR_BEYOND)));
    assert!(!over(&nest("impl Fn(", ")", "u8", FAR_BEYOND)));
}

#[test]
fn an_inferred_type_adds_one() {
    boundary("inferred", INFERRED, &|n| nest("Vec<", ">", "_", n));
    let base = nest("Vec<", ">", "_", INFERRED - 1);
    assert!(!over(&format!("{}{base}", "& ".repeat(REFERENCES_TO_THE_LIMIT - 1))));
    assert!(over(&format!("{}{base}", "& ".repeat(REFERENCES_TO_THE_LIMIT))));
}

#[test]
fn each_reference_adds_one_and_the_limit_itself_is_allowed() {
    let base = nest("Vec<", ">", "u8", PATHS - 1);
    assert!(!over(&format!("{}{base}", "& ".repeat(REFERENCES_TO_THE_LIMIT))));
    assert!(over(&format!("{}{base}", "& ".repeat(REFERENCES_TO_THE_LIMIT + 1))));
}

#[test]
fn each_raw_pointer_adds_one() {
    let base = nest("Vec<", ">", "u8", PATHS - 1);
    assert!(!over(&format!("{}{base}", "*const ".repeat(REFERENCES_TO_THE_LIMIT))));
    assert!(over(&format!("{}{base}", "*const ".repeat(REFERENCES_TO_THE_LIMIT + 1))));
}

#[test]
fn a_reference_does_not_deepen_the_types_below_it() {
    let base = nest("Vec<", ">", "u8", PATHS - 1);
    assert!(!over(&format!("&{base}")));
}

#[test]
fn the_length_of_an_array_adds_nothing() {
    let long = "[u8; { let a = 1; let b = 2; let c = 3; a + b + c }]";
    assert!(!over(long));
}

#[test]
fn the_report_is_at_the_type_and_each_written_type_is_scored_on_its_own() {
    let big = nest("Vec<", ">", "u8", PATHS);
    let source = format!("fn f(a: {big}, b: u8, c: {big}) {{}}\n");
    let found = sure(CHECK, &source);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0], "1:9");
}

#[test]
fn a_parameter_a_return_value_a_field_a_let_a_constant_and_a_static_are_scored() {
    let big = nest("Vec<", ">", "u8", PATHS);
    for source in [
        format!("fn f(x: {big}) {{}}\n"),
        format!("fn f() -> {big} {{ todo!() }}\n"),
        format!("struct S {{ field: {big} }}\n"),
        format!("fn f() {{ let x: {big} = todo!(); }}\n"),
        format!("const C: {big} = todo!();\n"),
        format!("static S: {big} = todo!();\n"),
        format!("impl S {{ fn f(x: {big}) {{}} }}\n"),
        format!("trait T {{ fn f(x: {big}); }}\n"),
    ] {
        assert_eq!(reported(CHECK, &source).len(), 1, "{source}");
    }
}

#[test]
fn a_type_that_no_signature_field_or_binding_writes_is_not_scored() {
    let big = nest("Vec<", ">", "u8", PATHS);
    for source in [format!("type Alias = {big};\n"), format!("fn f() {{ let x = todo!(); let y = x as {big}; }}\n")] {
        assert!(reported(CHECK, &source).is_empty(), "{source}");
    }
}

#[test]
fn the_functions_of_a_trait_impl_are_left_to_the_trait_but_inherent_ones_are_scored() {
    let big = nest("Vec<", ">", "u8", PATHS);
    let in_trait_impl = format!("impl Tr for S {{ fn f(x: {big}) {{}} fn g() -> {big} {{ todo!() }} }}\n");
    assert!(reported(CHECK, &in_trait_impl).is_empty());
    let nested = format!("impl Tr for S {{ fn f() {{ fn inner(x: {big}) {{}} }} }}\n");
    assert!(reported(CHECK, &nested).is_empty());
    let field_in_impl_body = format!("impl Tr for S {{ fn f() {{ let x: {big} = todo!(); }} }}\n");
    assert_eq!(reported(CHECK, &field_in_impl_body).len(), 1);
    let after = format!("impl Tr for S {{ fn f() {{}} }}\nfn g(x: {big}) {{}}\n");
    assert_eq!(reported(CHECK, &after).len(), 1);
}
