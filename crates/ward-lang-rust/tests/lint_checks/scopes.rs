//! `rust-similar-names` and `rust-single-call-fn` on parsed Rust code: both leave test code alone.

use crate::support::{reported, unsure};

const SIMILAR: &str = "rust-similar-names";
const SINGLE: &str = "rust-single-call-fn";
const PAIR: &str = "let abcd = 1;\n    let abce = 2;";

#[test]
fn two_bindings_one_letter_apart_are_reported_at_the_second() {
    let source = format!("fn run() {{\n    {PAIR}\n}}\n");
    assert_eq!(reported(SIMILAR, &source), ["3:9"]);
}

#[test]
fn a_test_function_is_left_alone() {
    let source = format!("#[test]\nfn run() {{\n    {PAIR}\n}}\n");
    assert!(reported(SIMILAR, &source).is_empty());
}

#[test]
fn a_function_in_a_test_module_is_left_alone_and_the_next_function_is_not() {
    let source = format!("#[cfg(test)]\nmod tests {{\n    fn helper() {{\n        {PAIR}\n    }}\n}}\nfn run() {{\n    {PAIR}\n}}\n");
    assert_eq!(reported(SIMILAR, &source), ["10:9"]);
}

#[test]
fn a_function_that_is_not_in_test_code_is_reported_even_beside_a_test_function() {
    let source = format!("#[test]\nfn first() {{\n    {PAIR}\n}}\nfn second() {{\n    {PAIR}\n}}\n");
    assert_eq!(reported(SIMILAR, &source), ["8:9"]);
}

#[test]
fn a_private_function_called_once_is_reported_as_a_guess() {
    let source = "fn helper() {}\nfn main() {\n    helper();\n}\n";
    assert_eq!(unsure(SINGLE, source), ["1:1"]);
}

#[test]
fn a_function_in_test_code_is_left_alone() {
    let source = "#[cfg(test)]\nmod tests {\n    fn helper() {}\n    #[test]\n    fn run() {\n        helper();\n    }\n}\n";
    assert!(reported(SINGLE, source).is_empty());
    let marked = "#[test]\nfn helper() {}\nfn main() {\n    helper();\n}\n";
    assert!(reported(SINGLE, marked).is_empty());
}

#[test]
fn a_function_after_a_test_module_is_still_checked() {
    let source = "#[cfg(test)]\nmod tests {\n    fn other() {}\n}\nfn helper() {}\nfn main() {\n    helper();\n}\n";
    assert_eq!(unsure(SINGLE, source), ["5:1"]);
}
