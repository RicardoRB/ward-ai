//! A value declared `any` that a type guard narrows is not `any` where the guard holds, and is
//! again from the next assignment and in the other branch.

use super::unsafe_any::{argument_reports, argument_silent, returns_any_for};

const GUARDS: &str = "declare function isText(v: unknown): v is string; declare function take(n: number): void; declare const other: any; ";

fn silent(cases: &[&str]) {
    argument_silent(GUARDS, cases);
}

fn reports(cases: &[&str]) {
    argument_reports(GUARDS, cases);
}

#[test]
fn a_guarded_value_is_not_any_even_when_the_name_is_assigned() {
    silent(&[
        "function f(v: any) { if (isText(v)) { take(v); } }",
        "function f(v: any) { if (v !== other && isText(v)) { v = other(v); } }",
        "function f(v: any) { if (isText(v)) { v = JSON.parse(take(v)); } }",
        "function f(v: any) { if (!isText(v)) { return; } take(v); v = other; }",
    ]);
}

#[test]
fn a_value_is_any_before_the_guard_in_the_other_branch_and_after_an_assignment() {
    reports(&[
        "function f(v: any) { take(v); if (isText(v)) { v.trim(); } }",
        "function f(v: any) { if (isText(v)) { v.trim(); } else { take(v); } }",
        "function f(v: any) { if (isText(v)) { v = other; take(v); } }",
        "function f(v: any) { if (!isText(v)) { return; } v = other; take(v); }",
        "function f(v: any, seen: any) { if (seen.has(v)) { take(v); } }",
    ]);
}

#[test]
fn a_guard_that_cannot_be_resolved_leaves_the_value_unknown() {
    silent(&[
        "import { isGone } from 'gone'; function f(v: any) { if (isGone(v)) { take(v); } }",
        "import { isGone } from 'gone'; function f(v: any) { return isGone(v) && take(v); }",
        "import { isGone } from 'gone'; function f(v: any) { if (!isGone(v)) { return; } take(v); v = other; }",
    ]);
}

#[test]
fn the_prototype_of_a_class_is_the_class() {
    let classes = "declare function take(n: object): void; declare class Plain { a: number } declare class Box<T> { a: T } ";
    argument_silent(classes, &["take(Plain.prototype);", "take(Box.prototype);", "function f() { take(Plain.prototype); }"]);
    argument_reports(classes, &["declare const other: { prototype: any }; take(other.prototype);"]);
}

#[test]
fn an_any_initial_value_takes_the_generic_reduce() {
    let steps = "declare function fold(step: (all: string, key: string) => string): string; declare function fold(step: (all: string, key: string) => string, start: string): string; declare function fold<U>(step: (all: U, key: string) => U, start: U): U; declare const store: any; declare function take(n: number): void; declare function next(n: number): number; ";
    argument_silent(steps, &[
        "fold((all, key) => all, store);",
        "fold((all, key) => { all[key] = 1; return all; }, store);",
    ]);
    argument_reports(steps, &[
        "fold((all: number, key) => next(all), store);",
        "fold((all: string, key) => all, store);",
        "fold((all, key) => all, store); take(store);",
    ]);
}

#[test]
fn a_decorated_class_of_another_file_is_read_as_exported() {
    for head in ["@Sealed\nexport class", "@Sealed()\nexport class", "@Sealed({ a: 1 }) @Sealed\nexport class", "export @Sealed() class"] {
        let file = format!("declare const Sealed: any;\n{head} Recipe {{ @Sealed() title = ''; constructor(@Sealed('x') id?: number) {{}} }}\n");
        assert!(returns_any_for(&file, "import { Recipe } from './recipe';"), "{head}");
    }
    let by_default = "declare const Sealed: any;\n@Sealed()\nexport default class Recipe {}\n";
    assert!(returns_any_for(by_default, "import Recipe from './recipe';"));
}
