//! `rust-match-same-arms` on parsed Rust code: which arms of a `match` spell the body of an earlier one, and when the
//! names they bind have a type that lets the arms merge.

use crate::support::{reported, sure, unsure};

const CHECK: &str = "rust-match-same-arms";

fn matched(declarations: &str, arms: &[&str]) -> String {
    format!("{declarations}\nfn f(k: Kind) -> u32 {{\n    match k {{\n        {}\n    }}\n}}\n", arms.join(",\n        "))
}

const TUPLES: &str = "enum Kind {\n    A(u32),\n    B(u32),\n    C(String),\n    D,\n}\n";

#[test]
fn an_arm_that_spells_the_body_of_an_earlier_arm_is_reported_at_the_later_arm() {
    let source = matched(TUPLES, &["Kind::D => 1", "Kind::A(_) => 2", "Kind::B(_) => 2"]);
    assert_eq!(sure(CHECK, &source), ["12:9"]);
}

#[test]
fn arms_with_other_bodies_a_guard_a_wildcard_or_an_attribute_are_not_reported() {
    assert!(reported(CHECK, &matched(TUPLES, &["Kind::D => 1", "Kind::A(_) => 2", "Kind::B(_) => 3"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["Kind::A(_) if true => 2", "Kind::B(_) => 2", "Kind::D => 3"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["Kind::A(_) => 2", "Kind::B(_) if true => 2", "Kind::D => 3"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["_ => 2", "Kind::B(_) => 2"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["Kind::A(_) => 2", "_ => 2"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["#[cfg(test)] Kind::A(_) => 2", "Kind::B(_) => 2", "_ => 3"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["Kind::A(_) => 2", "#[cfg(test)] Kind::B(_) => 2", "_ => 3"])).is_empty());
}

#[test]
fn arms_that_bind_names_of_one_declared_type_may_merge() {
    let source = matched(TUPLES, &["Kind::A(n) => n", "Kind::B(n) => n", "_ => 0"]);
    assert_eq!(sure(CHECK, &source), ["11:9"]);
}

#[test]
fn arms_that_bind_names_of_two_types_cannot_merge() {
    let source = matched(TUPLES, &["Kind::A(n) => n.len()", "Kind::C(n) => n.len()", "_ => 0"]);
    assert!(reported(CHECK, &source).is_empty());
}

#[test]
fn the_name_that_a_variant_is_matched_by_decides_its_types_when_the_path_names_the_enum() {
    let declarations = "enum Kind {\n    A(u32),\n}\nenum Other {\n    A(String),\n}\n";
    let source = matched(declarations, &["Kind::A(n) => n.len()", "Other::A(n) => n.len()", "_ => 0"]);
    assert!(reported(CHECK, &source).is_empty());
    let same = "enum Kind {\n    A(u32),\n}\nenum Other {\n    A(u32),\n}\n";
    assert_eq!(reported(CHECK, &matched(same, &["Kind::A(n) => n", "Other::A(n) => n", "_ => 0"])).len(), 1);
    let ambiguous = matched(declarations, &["A(n) => n.len()", "Kind::A(n) => n.len()", "_ => 0"]);
    assert!(reported(CHECK, &ambiguous).is_empty());
}

#[test]
fn a_struct_variant_binds_its_fields_by_name_with_their_declared_types() {
    let declarations = "enum Kind {\n    A { n: u32 },\n    B { n: u32 },\n    C { n: String },\n}\n";
    assert_eq!(reported(CHECK, &matched(declarations, &["Kind::A { n } => n", "Kind::B { n } => n", "_ => 0"])).len(), 1);
    assert!(reported(CHECK, &matched(declarations, &["Kind::A { n } => n", "Kind::C { n } => n", "_ => 0"])).is_empty());
    assert_eq!(reported(CHECK, &matched(declarations, &["Kind::A { n: m } => m", "Kind::B { n: m } => m", "_ => 0"])).len(), 1);
    assert!(reported(CHECK, &matched(declarations, &["Kind::A { n: m } => m", "Kind::C { n: m } => m", "_ => 0"])).is_empty());
}

#[test]
fn a_field_that_is_not_declared_or_a_name_bound_outside_a_declared_variant_has_no_type() {
    let declarations = "enum Kind {\n    A { n: u32 },\n    B { n: u32 },\n}\n";
    assert!(reported(CHECK, &matched(declarations, &["Kind::A { z } => z", "Kind::B { z } => z", "_ => 0"])).is_empty());
    let library = matched("enum Kind {\n    A,\n    B,\n}\n", &["other => other.len()", "more => other.len()"]);
    assert!(reported(CHECK, &library).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["Some(n) => n", "Ok(n) => n", "_ => 0"])).is_empty());
    assert!(reported(CHECK, &matched(TUPLES, &["Kind::A(n) => n", "Kind::Z(n) => n", "_ => 0"])).is_empty());
}

#[test]
fn a_tuple_variant_field_is_found_by_its_position() {
    let declarations = "enum Kind {\n    A(u32, String),\n    B(u32, String),\n    C(String, u32),\n}\n";
    assert_eq!(reported(CHECK, &matched(declarations, &["Kind::A(n, s) => n", "Kind::B(n, s) => n", "_ => 0"])).len(), 1);
    assert!(reported(CHECK, &matched(declarations, &["Kind::A(n, s) => n", "Kind::C(n, s) => n", "_ => 0"])).is_empty());
    assert!(reported(CHECK, &matched(declarations, &["Kind::A(n, s) => n", "Kind::B(n) => n", "_ => 0"])).is_empty());
}

#[test]
fn alternatives_literals_ranges_and_wildcards_bind_nothing() {
    let source = matched(TUPLES, &["Kind::A(_) | Kind::B(_) => 1", "Kind::D => 2", "Kind::C(_) => 1"]);
    assert_eq!(reported(CHECK, &source).len(), 1);
    let literals = "fn f(n: u32) -> u32 {\n    match n {\n        1 => 5,\n        2..=3 => 5,\n        _ => 0,\n    }\n}\n";
    assert_eq!(sure(CHECK, literals), ["4:9"]);
}

#[test]
fn an_arm_between_the_two_that_may_match_the_same_value_makes_the_finding_a_guess() {
    let source = matched(TUPLES, &["Kind::A(_) => 1", "other => 2", "Kind::B(_) => 1"]);
    assert_eq!(unsure(CHECK, &source), ["12:9"]);
    let apart = matched(TUPLES, &["Kind::A(_) => 1", "Kind::D => 2", "Kind::B(_) => 1"]);
    assert_eq!(sure(CHECK, &apart), ["12:9"]);
    let same_body = matched(TUPLES, &["Kind::A(_) => 1", "other => 1", "Kind::B(_) => 1"]);
    assert_eq!(sure(CHECK, &same_body), ["12:9"]);
}

#[test]
fn a_constructor_that_names_the_other_arm_makes_the_arms_overlap() {
    let source = matched("enum Kind { A, B }\n", &["Kind::A => 1", "Kind::A | Kind::B => 2", "Kind::B => 1"]);
    assert_eq!(unsure(CHECK, &source).len(), 1);
}
