//! How the native resolver types number literals, including the ones that start with a `.`.

use super::scenarios::{project, type_of};

const NUMBER: &str = "number";

fn check(unit: &str, cases: &[(&str, &str)]) {
    let p = project(unit);
    for (token, expected) in cases {
        assert_eq!(type_of(&p, token), *expected, "{token}");
    }
}

#[test]
fn negating_a_number_literal_keeps_the_literal_and_negating_anything_else_is_a_number() {
    let unit = "declare const s: string;
const a = -.5;
const b = -1.5;
const c = -s;
const d = +1;
const e = +.5;
const f = -(-.5);
";
    check(unit, &[("-.5", "-.5"), ("-1.5", "-1.5"), ("-s", NUMBER), ("+1", NUMBER), ("+.5", NUMBER)]);
}

#[test]
fn a_mutable_variable_of_a_number_literal_widens_to_number() {
    let unit = "let a = .5;
let b = -.5;
let c = 12;
let d = -3;
let e = 1.5e3;
const g = [a, b, c, d, e];
const h = [a, b];
";
    check(unit, &[("[a, b, c, d, e]", "number[]"), ("[a, b]", "number[]")]);
}

#[test]
fn a_number_literal_is_boxed_as_a_number_to_find_its_members() {
    let unit = "const a = (.5).toFixed(1);
const b = (1.5).toFixed(1);
const c = (-.5).toFixed(1);
const d = (-2).toFixed(1);
const e = (true).valueOf();
const f = (\"s\").toUpperCase();
const g = (null).toFixed(1);
";
    check(unit, &[("(.5).toFixed(1)", "string"), ("(1.5).toFixed(1)", "string"), ("(-.5).toFixed(1)", "string"), ("(-2).toFixed(1)", "string"), ("(true).valueOf()", "boolean"), ("(\"s\").toUpperCase()", "string"), ("(null).toFixed(1)", "-")]);
}
