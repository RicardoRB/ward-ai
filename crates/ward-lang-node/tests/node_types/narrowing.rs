//! Which members of a type each kind of test keeps. Each case is the body of a function of the
//! parameter `v`; the expected type is the one of the last `v` of the body, `-` when it is unknown.

use super::scenarios::{project, type_of};

const SEND: &str = "declare function send(x: unknown): boolean; ";

/// Checks each body of `function f(v: declared, w: string)` after `preamble`.
fn check(preamble: &str, declared: &str, cases: &[(&str, &str)]) {
    for (body, expected) in cases {
        let unit = format!("{SEND}{preamble} function f(v: {declared}, w: string) {{ {body} }}");
        assert_eq!(type_of(&project(&unit), "v"), *expected, "{declared}: {body}");
    }
}

#[test]
fn a_strict_comparison_with_null_or_undefined_keeps_only_that_one_and_a_loose_one_keeps_both() {
    check("", "'a' | null | undefined", &[
        ("if (v === null) { send(v); }", "null"),
        ("if (v !== null) { send(v); }", "\"a\" | undefined"),
        ("if (v === undefined) { send(v); }", "undefined"),
        ("if (v == null) { send(v); }", "null | undefined"),
        ("if (v != undefined) { send(v); }", "\"a\""),
        ("if (v == 'a') { send(v); }", "\"a\""),
        ("if (null === v) { send(v); }", "null"),
    ]);
    check("", "'a' | 'b'", &[("if (v == 'a') { send(v); }", "\"a\""), ("if (v != 'a') { send(v); }", "\"b\"")]);
}

#[test]
fn a_comparison_with_a_literal_keeps_the_members_of_its_kind() {
    check("", "boolean | string", &[
        ("if (v === true) { send(v); }", "true"),
        ("if (v === false) { send(v); }", "false"),
        ("if (v !== true) { send(v); }", "false | string"),
        ("if (v === 'a') { send(v); }", "\"a\""),
    ]);
    check("", "string | null", &[("if (v === 'a') { send(v); }", "\"a\""), ("if (v !== 'a') { send(v); }", "string | null")]);
    check("", "1 | 2", &[("if (v === 1) { send(v); }", "1")]);
    check("", "number | string", &[("if (v === -1) { send(v); }", "-1"), ("if (v === 1) { send(v); }", "1")]);
    check("declare const one: 1n;", "bigint | string", &[("if (v === one) { send(v); }", "1n")]);
}

#[test]
fn a_comparison_with_a_value_of_a_wide_type_says_something_only_when_it_holds() {
    let declared = "string | number | undefined";
    check("declare const n: number; declare function other(): boolean;", declared, &[
        ("if (v !== n) { send(v); }", declared),
        ("if (v === n) { send(v); }", "-"),
        ("if (v !== other()) { send(v); }", "-"),
    ]);
    check("class Holder { static value: string }", declared, &[("if (v === Holder.value) { send(v); }", "-")]);
}

#[test]
fn a_truthiness_test_drops_the_members_that_cannot_have_the_outcome() {
    check("", "0 | 1", &[("if (v) { send(v); }", "1"), ("if (!v) { send(v); }", "0")]);
    check("", "'' | 'a'", &[("if (v) { send(v); }", "\"a\""), ("if (!v) { send(v); }", "\"\"")]);
    check("", "0n | 1n", &[("if (!v) { send(v); }", "0n")]);
    check("", "boolean | undefined", &[("if (v) { send(v); }", "true")]);
    check("class Cat { purr() {} }", "Cat | string", &[("if (!v) { send(v); }", "string"), ("if (v) { send(v); }", "Cat | string")]);
    check("interface Pet { name: string }", "Pet | undefined", &[("if (!v) { send(v); }", "undefined")]);
    check("", "(() => void) | undefined", &[("if (!v) { send(v); }", "undefined")]);
    check("import { Ext } from 'gone';", "Ext | undefined", &[("if (!v) { send(v); }", "-")]);
    check("", "unknown", &[("if (v) { send(v); }", "unknown")]);
}

#[test]
fn a_truthiness_test_of_a_discriminant_property_keeps_the_members_that_can_pass_it() {
    let shapes = "interface Done { ok: true; value: string } interface Failed { ok: false; error: string }";
    check(shapes, "Done | Failed", &[("if (v.ok) { send(v); }", "Done"), ("if (!v.ok) { send(v); }", "Failed")]);
    check(shapes, "Done | Failed | undefined", &[
        ("if (v?.ok) { send(v); }", "Done"),
        ("if (!v?.ok) { send(v); }", "Failed | undefined"),
    ]);
}

#[test]
fn a_comparison_of_a_discriminant_property_follows_every_value_the_property_may_have() {
    let shapes = "interface Round { kind: 'circle' | 'oval' } interface Square { kind: 'square' }";
    check(shapes, "Round | Square", &[
        ("if (v.kind === 'circle') { send(v); }", "Round"),
        ("if (v.kind !== 'circle') { send(v); }", "Round | Square"),
        ("if (v.kind !== 'square') { send(v); }", "Round"),
    ]);
    check(shapes, "Round | Square | undefined", &[
        ("if (v?.kind === 'square') { send(v); }", "Square"),
        ("if (v?.kind !== 'square') { send(v); }", "Round | undefined"),
    ]);
}

#[test]
fn typeof_narrows_unknown_to_a_primitive_and_drops_the_other_kinds() {
    check("", "unknown", &[
        ("if (typeof v === 'string') { send(v); }", "string"),
        ("if ('boolean' === typeof v) { send(v); }", "boolean"),
        ("if (typeof v !== 'string') { send(v); }", "unknown"),
        ("if (typeof v === 'function') { send(v); }", "-"),
        ("switch (typeof v) { case 'number': send(v); }", "number"),
    ]);
    check("", "string | undefined", &[
        ("switch (typeof v) { case 'string': send(v); }", "string"),
        ("if (!v === false) { send(v); }", "string"),
    ]);
}

#[test]
fn unreadable_tests_of_a_union_leave_the_name_unknown_and_readable_parentheses_do_not() {
    check("", "string | undefined", &[
        ("if ((v !== undefined)) { send(v); }", "string"),
        ("if (!(v === undefined)) { send(v); }", "string"),
        ("if (v !== undefined && w) { send(v); }", "string"),
        ("if (w && v !== undefined) { send(v); }", "string"),
    ]);
}

#[test]
fn either_side_of_an_or_adds_its_members_once() {
    check("", "'a' | 'b' | 'c'", &[
        ("if (v === 'a' || v === 'b') { send(v); }", "\"a\" | \"b\""),
        ("if (!(v !== 'a' && v !== 'b')) { send(v); }", "\"a\" | \"b\""),
    ]);
    check("", "unknown", &[
        ("if (v === 'a' || v === 'a') { send(v); }", "\"a\""),
        ("if (v === 'a' || v === 'b') { send(v); }", "\"a\" | \"b\""),
    ]);
}

#[test]
fn the_left_operand_of_a_logical_operator_or_a_ternary_guards_only_what_it_can_reach() {
    let declared = "string | undefined";
    check("", declared, &[
        ("const x = v && 1;", declared),
        ("const x = v || 1;", declared),
        ("const x = v ? 1 : 2;", declared),
        ("const x = v !== undefined && send(v);", "string"),
        ("const x = v === undefined || send(v);", "string"),
        ("const x = v !== undefined ? send(v) : 0;", "string"),
        ("const x = v === undefined ? 0 : send(v);", "string"),
        ("const x = v ?? send(v);", "-"),
    ]);
}

#[test]
fn a_name_read_in_its_own_condition_keeps_its_declared_type() {
    let declared = "string | undefined";
    check("", declared, &[
        ("if (v) { return 1; }", declared),
        ("if (v !== undefined) { return 1; }", declared),
        ("const x = v !== undefined ? 1 : 2;", declared),
        ("while (v) { break; }", declared),
    ]);
}

#[test]
fn only_a_while_loop_narrows_its_body() {
    check("", "string | undefined", &[
        ("while (v !== undefined) { send(v); }", "string"),
        ("for (v; ; ) { send(v); }", "-"),
    ]);
}

#[test]
fn instanceof_keeps_the_classes_that_are_or_are_not_the_tested_one() {
    let classes = "class Cat { purr() {} } class Lion extends Cat {} class Dog {} class Fish {} import { Ext } from 'gone';";
    check(classes, "Cat | Dog", &[
        ("if (v instanceof Cat) { send(v); }", "Cat"),
        ("if (!(v instanceof Cat)) { send(v); }", "Dog"),
        ("if (v instanceof Fish) { send(v); }", "-"),
    ]);
    check(classes, "Lion | Dog", &[("if (v instanceof Cat) { send(v); }", "Lion")]);
    check(classes, "Cat | Lion", &[("if (!(v instanceof Cat)) { send(v); }", "never")]);
    check(classes, "Cat | Ext", &[("if (v instanceof Cat) { send(v); }", "-")]);
    check(classes, "Cat | Ext | Dog", &[("if (!(v instanceof Cat) && !(v instanceof Ext)) { send(v); }", "Dog")]);
    check(classes, "string | Cat", &[("if (v instanceof Cat) { send(v); }", "Cat")]);
    check(classes, "unknown", &[
        ("if (v instanceof Function) { send(v); }", "Function"),
        ("if (v instanceof Object) { send(v); }", "Object"),
        ("if (!(v instanceof Cat)) { send(v); }", "unknown"),
    ]);
    check(classes, "any", &[
        ("if (v instanceof Cat) { send(v); }", "Cat"),
        ("if (!(v instanceof Cat)) { send(v); }", "any"),
    ]);
    check(classes, "Cat | Dog", &[("if (w instanceof Cat && v) { send(v); }", "Cat | Dog"), ("if (v.x instanceof Cat) { send(v); }", "-")]);
}

#[test]
fn a_class_found_by_instanceof_keeps_its_members() {
    let unit = "class Cat { name: string = 'a' } function f(v: unknown) { if (v instanceof Cat) { return v.name; } }";
    assert_eq!(type_of(&project(unit), "v.name"), "string");
}

/// A chain of classes `C0`, `C1 extends C0`, ... up to `C{length}`.
fn chain(length: usize) -> String {
    let links: Vec<String> = (1..=length).map(|at| format!("class C{at} extends C{} {{}}", at - 1)).collect();
    format!("class C0 {{}} {} class Other {{}}", links.join(" "))
}

#[test]
fn a_base_class_is_followed_through_at_most_eight_extends() {
    check(&chain(8), "C8 | Other", &[("if (v instanceof C0) { send(v); }", "C8")]);
    check(&chain(9), "C9 | Other", &[("if (v instanceof C0) { send(v); }", "-")]);
}

#[test]
fn a_type_predicate_narrows_the_argument_it_names_to_the_type_it_names() {
    let preamble = "class Cat { name: string = 'a' } class Dog {} type Pet = Cat | Dog;
        declare function isCat(a: unknown, b: unknown): b is Cat; declare function isPet(a: unknown): a is Pet;";
    check(preamble, "unknown", &[
        ("if (isCat(w, v)) { send(v); }", "Cat"),
        ("if (isCat(v, w)) { send(v); }", "-"),
        ("if (isPet(v)) { send(v); }", "Cat | Dog"),
    ]);
}

#[test]
fn any_keeps_what_a_test_says_nothing_of_and_takes_the_type_a_test_names() {
    let preamble = "class Cat { name: string = 'a' } declare function isCat(a: unknown): a is Cat; declare function check(a: unknown): boolean;";
    check(preamble, "any", &[
        ("if (typeof v === 'string') { send(v); }", "string"),
        ("if (typeof v === 'object') { send(v); }", "any"),
        ("if (typeof v !== 'string') { send(v); }", "any"),
        ("if (v) { send(v); }", "any"),
        ("if (!v) { send(v); }", "any"),
        ("if (v === 1) { send(v); }", "any"),
        ("if (v === w) { send(v); }", "any"),
        ("if (v === w) { return 1; } send(v);", "any"),
        ("if (v.name === w) { return 1; } send(v);", "any"),
        ("if (typeof v.name !== 'string') { return 1; } send(v);", "any"),
        ("if (+v === +w) { return 1; } send(v);", "any"),
        ("if (!('id' in v) || v.size < 1) { return 1; } send(v);", "any"),
        ("if (v.name instanceof Cat || v.name.first || v['name']) { send(v); }", "any"),
        ("if (unread(v.name)) { send(v); }", "any"),
        ("if (unread(v)) { send(v); }", "-"),
        ("if (isCat(v) === true) { send(v); }", "Cat"),
        ("if (isCat(v) === false) { return 1; } send(v);", "Cat"),
        ("if (isCat(v) !== true) { send(v); }", "any"),
        ("if (v.constructor === Cat) { send(v); }", "-"),
        ("if (v.name) { send(v); }", "any"),
        ("if (v.name === 'a') { send(v); }", "any"),
        ("if (isCat(v)) { send(v); }", "Cat"),
        ("if (isCat(v) && isCat(v.name)) { send(v); }", "Cat"),
        ("if (check(v)) { send(v); }", "any"),
        ("const items = v.items ?? []; send(v);", "any"),
        ("if (v.accepts(v)) { send(v); }", "any"),
        ("const text = v.accepts(v) ?? w; send(v);", "any"),
        ("gone(v === w || v.name ? 1 : 2); send(v);", "any"),
        ("const text = check(v) && v.name; send(v);", "any"),
        ("v = v.next; while (v.next) { v = v.next; } send(v);", "any"),
        ("const cat = isCat(v) && v.name; send(v);", "-"),
        ("if (typeof v === 'function') { v = {}; } send(v);", "any"),
        ("if (typeof v === 'string') { v = {}; } send(v);", "-"),
        ("const kind = typeof v; switch (kind) { case 'string': send(v); }", "-"),
        ("const cat = v instanceof Cat; if (cat) { send(v); }", "-"),
        ("const cat = v.constructor === Cat; if (cat) { send(v); }", "-"),
        ("const cat = unread((v)); if (cat) { send(v); }", "any"),
        ("const cat = unread((v)) || w; if (cat) { send(v); }", "-"),
    ]);
}

#[test]
fn what_a_loop_goes_through_is_not_tested_and_its_condition_is() {
    let declared = "string | undefined";
    check("", declared, &[
        ("for (const each of v) { gone(each); } send(v);", declared),
        ("for (const each in v) { gone(each); } send(v);", declared),
        ("while (v) { gone(v); } send(v);", "-"),
    ]);
    check("", "any", &[("for (const each of v.items) { gone(each); } send(v);", "any")]);
}

#[test]
fn a_predicate_on_a_property_of_a_union_leaves_the_name_unknown() {
    let preamble = "interface A { kind: 'a' } interface B { kind: 'b' } declare function isA(a: unknown): a is 'a';";
    check(preamble, "A | B", &[("if (isA(v.kind)) { send(v); }", "-")]);
}

#[test]
fn a_type_predicate_written_on_an_arrow_function_names_a_type_of_the_unit() {
    let preamble = "class Cat {} class Dog {} type Pet = Cat | Dog; const isPet = (a: unknown): a is Pet => true;";
    check(preamble, "unknown", &[("if (isPet(v)) { send(v); }", "Cat | Dog")]);
}

#[test]
fn a_nested_if_leaves_only_when_both_of_its_branches_do() {
    let declared = "string | undefined";
    check("", declared, &[
        ("if (v === undefined) { if (w) { return 1; } else { return 2; } } send(v);", "string"),
        ("if (v === undefined) { if (w) { return 1; } } send(v);", declared),
    ]);
}

#[test]
fn an_enum_narrows_only_to_all_of_it_or_to_nothing() {
    let color = "enum Color { Red, Green }";
    check(color, "Color | undefined", &[
        ("if (v !== undefined) { send(v); }", "-"),
        ("if (v === undefined) { send(v); }", "-"),
    ]);
    check(color, "Color", &[("if (v) { send(v); }", "Color")]);
}

/// `A1 = A2`, ..., `A{length} = Color | undefined`.
fn aliases(length: usize) -> String {
    let links: Vec<String> = (1..length).map(|at| format!("type A{at} = A{};", at + 1)).collect();
    format!("enum Color {{ Red, Green }} {} type A{length} = Color | undefined;", links.join(" "))
}

#[test]
fn an_enum_behind_more_than_eight_type_levels_is_not_opened() {
    check(&aliases(6), "A1", &[("if (v !== undefined) { send(v); }", "-")]);
    check(&aliases(7), "A1", &[("if (v !== undefined) { send(v); }", "Color")]);
}

#[test]
fn a_call_that_may_not_return_leaves_the_name_unknown_after_it() {
    let declared = "string | undefined";
    check("declare function log(): void;", declared, &[
        ("if (v === undefined) { log(); } send(v);", declared),
        ("if (v === undefined) { gone(); } send(v);", "-"),
    ]);
}
