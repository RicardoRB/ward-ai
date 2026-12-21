//! `rust-struct-field-names` and `rust-enum-variant-names` on parsed Rust code: which sets of names share a word.

use crate::support::{reported, sure};

const FIELDS: &str = "rust-struct-field-names";
const VARIANTS: &str = "rust-enum-variant-names";

fn structure(fields: &[&str]) -> String {
    let body: Vec<String> = fields.iter().map(|field| format!("    {field}: u32,")).collect();
    format!("struct Holder {{\n{}\n}}\n", body.join("\n"))
}

fn enumeration(variants: &[&str]) -> String {
    format!("enum Kind {{\n    {},\n}}\n", variants.join(",\n    "))
}

#[test]
fn fields_that_all_start_with_one_word_are_reported_at_the_struct() {
    assert_eq!(sure(FIELDS, &structure(&["user_id", "user_name", "user_age"])), ["1:1"]);
}

#[test]
fn fields_that_all_end_with_one_word_are_reported() {
    assert_eq!(sure(FIELDS, &structure(&["first_id", "second_id", "third_id"])), ["1:1"]);
}

#[test]
fn camel_case_names_are_split_into_words() {
    assert_eq!(reported(FIELDS, &structure(&["userId", "userName", "userAge"])).len(), 1);
}

#[test]
fn fields_that_share_no_word_are_not_reported() {
    assert!(reported(FIELDS, &structure(&["a_x", "b_y", "c_z"])).is_empty());
    assert!(reported(FIELDS, &structure(&["user_id", "name_text", "age_value"])).is_empty());
}

#[test]
fn fewer_than_three_fields_or_a_field_of_one_word_are_not_enough() {
    assert!(reported(FIELDS, &structure(&["user_id", "user_name"])).is_empty());
    assert!(reported(FIELDS, &structure(&["user_id", "user_name", "other"])).is_empty());
    assert!(reported(FIELDS, &structure(&["user", "user_name", "user_age"])).is_empty());
}

#[test]
fn a_field_that_repeats_the_name_of_its_struct_is_reported() {
    assert_eq!(reported(FIELDS, "struct User {\n    user_name: u32,\n    age: u32,\n}\n").len(), 1);
    assert_eq!(reported(FIELDS, "struct User {\n    name_user: u32,\n    age: u32,\n}\n").len(), 1);
    assert!(reported(FIELDS, "struct User {\n    name: u32,\n    age: u32,\n}\n").is_empty());
    assert!(reported(FIELDS, "struct User {\n    user: u32,\n    age: u32,\n}\n").is_empty());
}

#[test]
fn variants_that_all_start_or_end_with_one_word_are_reported_at_the_enum() {
    assert_eq!(sure(VARIANTS, &enumeration(&["UserId", "UserName", "UserAge"])), ["1:1"]);
    assert_eq!(sure(VARIANTS, &enumeration(&["FirstId", "SecondId", "ThirdId"])), ["1:1"]);
}

#[test]
fn variants_that_share_no_word_or_are_too_few_are_not_reported() {
    assert!(reported(VARIANTS, &enumeration(&["AX", "BY", "CZ"])).is_empty());
    assert!(reported(VARIANTS, &enumeration(&["UserId", "NameText", "AgeValue"])).is_empty());
    assert!(reported(VARIANTS, &enumeration(&["UserId", "UserName"])).is_empty());
    assert!(reported(VARIANTS, &enumeration(&["UserId", "UserName", "Other"])).is_empty());
}

#[test]
fn a_variant_that_repeats_the_name_of_its_enum_is_reported() {
    assert_eq!(reported(VARIANTS, "enum Kind {\n    KindA,\n    Other,\n}\n").len(), 1);
    assert!(reported(VARIANTS, "enum Kind {\n    A,\n    Other,\n}\n").is_empty());
}

#[test]
fn a_public_enum_is_left_out() {
    let source = format!("pub {}", enumeration(&["UserId", "UserName", "UserAge"]));
    assert!(reported(VARIANTS, &source).is_empty());
}
