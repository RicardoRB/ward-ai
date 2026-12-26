//! `rust-needless-lifetimes` on parsed Rust code: which named lifetimes of a function the elision rules give back.

use crate::support::{reported, sure, unsure};

const CHECK: &str = "rust-needless-lifetimes";

#[test]
fn a_lifetime_named_once_in_the_input_reference_and_once_in_the_output_is_reported_at_its_declaration() {
    let source = "fn first<'a>(items: &'a [u32]) -> &'a u32 {\n    &items[0]\n}\n";
    assert_eq!(sure(CHECK, source), ["1:10"]);
}

#[test]
fn a_method_with_a_borrowed_self_is_reported() {
    let source = "struct S { name: String }\nimpl S {\n    fn name<'a>(&'a self) -> &'a str {\n        &self.name\n    }\n}\n";
    assert_eq!(sure(CHECK, source), ["3:13"]);
}

#[test]
fn a_where_clause_stops_the_report() {
    let source = "fn first<'a, T>(items: &'a [T]) -> &'a T\nwhere\n    T: Copy,\n{\n    &items[0]\n}\n";
    assert!(reported(CHECK, source).is_empty());
    let one_param = "fn first<'a>(items: &'a [u32]) -> &'a u32\nwhere\n    u32: Copy,\n{\n    &items[0]\n}\n";
    assert!(reported(CHECK, one_param).is_empty());
}

#[test]
fn a_lifetime_that_is_named_somewhere_else_or_more_than_once_is_not_reported() {
    let in_body = "fn first<'a>(items: &'a [u32]) -> &'a u32 {\n    let item: &'a u32 = &items[0];\n    item\n}\n";
    assert!(reported(CHECK, in_body).is_empty());
    let twice = "fn pick<'a>(x: &'a u32, y: &'a u32) -> &'a u32 {\n    x\n}\n";
    assert!(reported(CHECK, twice).is_empty());
    let no_input = "fn make<'a>(n: u32) -> &'a u32 {\n    &1\n}\n";
    assert!(reported(CHECK, no_input).is_empty());
    let no_output = "fn take<'a>(x: &'a u32) {\n    drop(x);\n}\n";
    assert!(reported(CHECK, no_output).is_empty());
}

#[test]
fn a_lifetime_written_in_the_arguments_of_a_path_or_of_the_output_is_left_alone() {
    let input_path = "fn parse<'a>(parser: Parser<'a>) -> &'a str {\n    parser.text()\n}\n";
    assert!(reported(CHECK, input_path).is_empty());
    let output_path = "fn parse<'a>(text: &'a str) -> Parser<'a> {\n    Parser::new(text)\n}\n";
    assert!(reported(CHECK, output_path).is_empty());
}

#[test]
fn a_second_reference_or_an_anonymous_lifetime_in_the_inputs_stops_the_elision() {
    let second = "fn pick<'a>(x: &'a u32, y: &u32) -> &'a u32 {\n    x\n}\n";
    assert!(reported(CHECK, second).is_empty());
    let anonymous = "fn pick<'a>(x: &'a u32, y: Parser<'_>) -> &'a u32 {\n    x\n}\n";
    assert!(reported(CHECK, anonymous).is_empty());
}

#[test]
fn more_than_one_generic_parameter_or_a_lifetime_on_no_reference_is_not_reported() {
    let two = "fn first<'a, 'b>(items: &'a [u32], other: &'b u32) -> &'a u32 {\n    &items[0]\n}\n";
    assert!(reported(CHECK, two).is_empty());
    let none = "fn first(items: &[u32]) -> &u32 {\n    &items[0]\n}\n";
    assert!(reported(CHECK, none).is_empty());
    let type_only = "fn first<T>(items: &[T]) -> &T {\n    &items[0]\n}\n";
    assert!(reported(CHECK, type_only).is_empty());
}

#[test]
fn an_input_type_that_may_hide_a_lifetime_makes_the_finding_a_guess() {
    let unknown = "fn first<'a>(doc: &'a Doc) -> &'a u32 {\n    doc.first()\n}\n";
    assert_eq!(unsure(CHECK, unknown), ["1:10"]);
    assert!(sure(CHECK, unknown).is_empty());
    let declared = "struct Doc {\n    n: u32,\n}\nfn first<'a>(doc: &'a Doc) -> &'a u32 {\n    &doc.n\n}\n";
    assert_eq!(sure(CHECK, declared), ["4:10"]);
    let with_lifetime = "struct Doc<'x> {\n    n: &'x u32,\n}\nfn first<'a>(doc: &'a Doc) -> &'a u32 {\n    doc.n\n}\n";
    assert_eq!(unsure(CHECK, with_lifetime), ["4:10"]);
}

#[test]
fn every_kind_of_declaration_tells_whether_its_type_takes_a_lifetime() {
    for declaration in ["struct Doc { n: u32 }", "struct Doc(u32);", "enum Doc { A }", "union Doc { n: u32 }", "type Doc = u32;", "trait Doc {}"] {
        let source = format!("{declaration}\nfn first<'a>(doc: &'a Doc) -> &'a u32 {{\n    todo!()\n}}\n");
        assert_eq!(sure(CHECK, &source).len(), 1, "{declaration}");
    }
    for declaration in ["struct Doc<'x> { n: &'x u32 }", "struct Doc<'x>(&'x u32);", "enum Doc<'x> { A(&'x u32) }", "type Doc<'x> = &'x u32;", "trait Doc<'x> {}"] {
        let source = format!("{declaration}\nfn first<'a>(doc: &'a Doc) -> &'a u32 {{\n    todo!()\n}}\n");
        assert_eq!(unsure(CHECK, &source).len(), 1, "{declaration}");
    }
}

#[test]
fn the_standard_types_without_a_lifetime_keep_the_finding_sure() {
    for ty in ["str", "String", "Vec<u32>", "Option<u32>", "[u32]", "HashMap<u32, u32>"] {
        let source = format!("fn first<'a>(value: &'a {ty}) -> &'a u32 {{\n    todo!()\n}}\n");
        assert_eq!(sure(CHECK, &source).len(), 1, "{ty}");
    }
}

#[test]
fn every_input_type_must_be_known_not_only_the_first() {
    let source = "fn first<'a>(value: &'a str, doc: Doc) -> &'a u32 {\n    todo!()\n}\n";
    assert_eq!(unsure(CHECK, source).len(), 1);
}
