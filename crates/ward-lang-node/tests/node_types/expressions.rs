//! The facts the native resolver computes for expressions, declarations and operators of a unit,
//! as the Java `NativeNodeExpressionFactsTest` and `NativeNodeOperatorFactsTest` check them.

use super::scenarios::{ES5, LIB, TypeProject, UNIT, project, span, type_of};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::{ConstantValue, FactKind, TypeKind};

const NUMBER: &str = "number";

#[test]
fn types_variables_calls_and_members_from_declarations_and_initializers() {
    let unit = "interface Config { port: number; name?: string }
const config: Config = { port: 1 };
const port = config.port;
let count = 1;
const label = \"a\";
const names = [\"a\", \"b\"];
const first = names[0];
const lengths = names.map((n) => n.length);
const obj = { x: 1, y: \"s\" };
const sum = count + 2;
const text = label + count;
const same = count === 2;
const big = Math.max(1, 2);
function twice(x: number) { return x * 2; }
const t = twice(3);
const arrow = (n: number) => n + 1;
const a = arrow(2);
function id<T>(v: T): T { return v; }
const i = id(5);
";
    let p = project(unit);
    for (token, expected) in [
        ("config.port", NUMBER),
        ("config", "Config"),
        ("count", NUMBER),
        ("label", "\"a\""),
        ("names", "string[]"),
        ("names[0]", "string"),
        ("names.map((n) => n.length)", "number[]"),
        ("{ x: 1, y: \"s\" }", "{ x: number; y: string; }"),
        ("count + 2", NUMBER),
        ("label + count", "string"),
        ("count === 2", "boolean"),
        ("Math.max(1, 2)", NUMBER),
        ("twice(3)", NUMBER),
        ("arrow(2)", NUMBER),
        ("id(5)", NUMBER),
    ] {
        assert_eq!(type_of(&p, token), expected, "{token}");
    }
}

#[test]
fn a_call_gets_the_type_of_the_overload_that_its_arguments_leave_no_doubt_of() {
    let unit = "interface Track { frames: number }
interface List<T> {
  reduce(callback: (sum: T, each: T) => T): T;
  reduce(callback: (sum: T, each: T) => T, initial: T): T;
  reduce<U>(callback: (sum: U, each: T) => U, initial: U): U;
}
declare const tracks: List<Track>;
declare const counts: List<number>;
declare const start: unknown;
declare const given: Track;
declare function missing(): any;
const total = tracks.reduce((sum, each) => sum + each.frames, 0);
const longest = tracks.reduce((sum, each) => each, given);
const both = tracks.reduce((sum, each) => ({ frames: 1, more: 2 }), { frames: 1, more: 2 });
const added = counts.reduce((sum, each) => sum + each, 0);
const doubtful = tracks.reduce((other, each) => other, start);
";
    let p = project(unit);
    for (token, expected) in [
        ("tracks.reduce((sum, each) => sum + each.frames, 0)", NUMBER),
        ("tracks.reduce((sum, each) => each, given)", "Track"),
        ("counts.reduce((sum, each) => sum + each, 0)", NUMBER),
        ("tracks.reduce((sum, each) => ({ frames: 1, more: 2 }), { frames: 1, more: 2 })", "-"),
        ("tracks.reduce((other, each) => other, start)", "-"),
    ] {
        assert_eq!(type_of(&p, token), expected, "{token}");
    }
    let (call, body) = ("tracks.reduce((sum, each) => sum + each.frames, 0)", "sum + each.frames");
    let facts = p.answer(UNIT, &[call, body]);
    assert_eq!(facts.type_of(&span(unit, body)).map(|ty| ty.display()), Some(NUMBER.to_owned()));
}

#[test]
fn a_string_is_iterable_and_is_no_class_or_array() {
    let unit = "interface Iterable<T> { next(): T }
interface Sized { length: number }
class Box { value: number = 1 }
declare function first(list: Iterable<string>): 1;
declare function first(list: string): 2;
declare function sized(list: Sized): 1;
declare function sized(list: string): 2;
declare function boxed(list: Box): 1;
declare function boxed(list: string): 2;
declare function many(list: string[]): 1;
declare function many(list: string): 2;
";
    let calls = "first('a'); sized('a'); boxed('a'); many('a');";
    let p = project(&format!("{unit}{calls}"));
    for (token, expected) in [("first('a')", "-"), ("sized('a')", "-"), ("boxed('a')", "2"), ("many('a')", "2")] {
        assert_eq!(type_of(&p, token), expected, "{token}");
    }
}

#[test]
fn a_name_the_unit_binds_hides_the_global_of_the_same_name() {
    let unit = "declare const entries: { name: string }[];
for (const { name } of entries) { use(name); }
function outer() { function status(): string { return 'a'; } return [status]; }
";
    let es5 = format!("{ES5}declare const name: void; declare function status(): void;");
    let hidden = TypeProject::default().file(UNIT, unit).file(&format!("{LIB}lib.d.ts"), &es5);
    let read = TypeProject::default().file(UNIT, "use(name);").file(&format!("{LIB}lib.d.ts"), &es5);
    assert_eq!((type_of(&hidden, "name"), type_of(&hidden, "status")), ("-".to_owned(), "-".to_owned()));
    assert_eq!(type_of(&read, "name"), "void");
}

#[test]
fn an_optional_call_may_give_undefined() {
    let p = project("interface Args { text(): string } declare const args: Args | undefined; const t = args?.text();");
    assert_eq!(type_of(&p, "args?.text()"), "string | undefined");
}

#[test]
fn infers_a_type_parameter_through_arrays_generic_types_functions_and_unions() {
    let unit = "interface Box<T> { value: T }
declare const box: Box<string>;
declare const flags: boolean[];
declare const source: () => number;
function head<T>(items: T[]): T { return items[0]; }
function open<T>(b: Box<T>): T { return b.value; }
function run<T>(make: () => T): T { return make(); }
function orNull<T>(v: T | null): T { return v as T; }
const a = head(flags);
const b = open(box);
const c = run(source);
const d = orNull(1);
";
    let p = project(unit);
    for (token, expected) in [("head(flags)", "boolean"), ("open(box)", "string"), ("run(source)", NUMBER), ("orNull(1)", NUMBER)] {
        assert_eq!(type_of(&p, token), expected, "{token}");
    }
}

#[test]
fn leaves_what_needs_full_checking_unknown() {
    let unit = "import { gone } from \"missing\";
import { cond } from \"./cond\";
const a = gone();
const b = cond;
const c = nope.value;
const d = (window as any).anything;
const e = JSON.parse(\"1\");
";
    let p = project(unit).file("src/cond.d.ts", "export declare const cond: T extends string ? 1 : 2;\n");
    for token in ["gone()", "b", "nope.value", "(window as any).anything", "JSON.parse(\"1\")"] {
        assert_eq!(type_of(&p, token), "-", "{token}");
    }
}

#[test]
fn library_types_are_unknown_without_the_typescript_package() {
    let p = TypeProject::default().file(UNIT, "const a = Math.max(1, 2);\nconst b = [1].length;\n");
    assert_eq!(type_of(&p, "Math.max(1, 2)"), "-");
    assert_eq!(type_of(&p, "[1].length"), "-");
}

#[test]
fn shapes_and_overrides_follow_declared_heritage() {
    let unit = "interface Named { name: string }
abstract class Base { abstract run(): number; }
class Impl extends Base implements Named {
  name = \"x\";
  run(): number { return 1; }
}
";
    let p = project(unit);
    let base = &unit[unit.find("abstract class Base").unwrap()..unit.find("class Impl").unwrap() - 1];
    let implementation = &unit[unit.find("class Impl").unwrap()..=unit.rfind('}').unwrap()];
    let run = "run(): number { return 1; }";
    let named = "interface Named { name: string }";
    let facts = p.answer(UNIT, &[base, implementation, run, named]);

    let base_shape = facts.shape_of(&span(unit, base)).unwrap();
    assert_eq!(base_shape.kind, TypeKind::Class);
    assert!(base_shape.is_abstract);
    let supertypes: Vec<String> = facts.shape_of(&span(unit, implementation)).unwrap().supertypes.iter().map(|ty| ty.display()).collect();
    assert_eq!(supertypes, ["Base", "Named"]);
    assert_eq!(facts.shape_of(&span(unit, named)).unwrap().kind, TypeKind::Interface);
    let overrides: Vec<String> = facts.at(&span(unit, run)).more.overrides.iter().map(|target| format!("{}.{}", target.declaring_type.as_ref().unwrap().name, target.name)).collect();
    assert_eq!(overrides, ["Base.run"]);
}

#[test]
fn reads_decorators_and_constants() {
    let unit = "@Injectable()\nclass Service {\n  @Input() value = 1;\n}\nconst limit = 10;\nconst name = \"svc\";\nconst ratio = 1.5;\nconst on = true;\n";
    let p = project(unit);
    let class = &unit[..unit.find("const limit").unwrap() - 1];
    let facts = p.answer(UNIT, &[class, "10", "\"svc\"", "1.5", "true"]);

    assert_eq!(facts.at(&span(unit, class)).annotations, ["Injectable"]);
    assert_eq!(facts.constant(&span(unit, "10")), Some(&ConstantValue::Long(10)));
    assert_eq!(facts.constant(&span(unit, "\"svc\"")), Some(&ConstantValue::Text("svc".to_owned())));
    assert_eq!(facts.constant(&span(unit, "1.5")), Some(&ConstantValue::Double(1.5)));
    assert_eq!(facts.constant(&span(unit, "true")), Some(&ConstantValue::Bool(true)));
}

#[test]
fn answers_java_script_units_from_initializers() {
    let unit = "const items = [1, 2];\nconst n = items.length;\nfunction add(a, b) { return a + b; }\nconst s = add(1, 2);\n";
    let path = "src/app.js";
    let p = TypeProject::default().file(path, unit).file(&format!("{LIB}lib.d.ts"), "/// <reference lib=\"es5\" />\n").file(&format!("{LIB}lib.es5.d.ts"), ES5);
    let facts = p.answer(path, &["items.length", "add(1, 2)"]);

    assert_eq!(facts.type_of(&span(unit, "items.length")).map(|ty| ty.display()).as_deref(), Some(NUMBER));
    assert!(facts.type_of(&span(unit, "add(1, 2)")).is_none());
}

const OPERATORS: &str = "const n = 1;
let m = 2;
const s = \"a\";
let t = \"b\";
const big = 10n;
const a1 = typeof n;
const a2 = void n;
const a3 = !n;
const a4 = -n;
const a5 = -m;
const a6 = ~big;
const a7 = m++;
const b1 = m - 1;
const b2 = big - big;
const b3 = big + big;
const b4 = s + m;
const b5 = m < 3;
const b6 = m === 3 && s;
const b7 = t || \"x\";
const b8 = n ?? \"z\";
const c1 = m > 1 ? \"x\" : \"y\";
const c2 = m > 1 ? 1 : 1;
const e1 = [1, \"a\"];
const e2 = [];
const e3 = { a: 1, b: [true] };
const g1 = m as unknown;
const g2 = t!;
const h1 = `x${m}`;
const h2 = /re/;
const i1 = m = 5;
const i2 = delete t;
const i3 = m ** 2;
const j1 = (m, t);
const k1 = big < big;
const k2 = m + t;
const k3 = m + big;
const l1 = m > 1 ? m * 2 : 0;
const l2 = m > 1 ? \"x\" : t;
const l3 = m > 1 ? 1 : 2;
";

fn check_operators(cases: &[(&str, &str)]) {
    let p = project(OPERATORS);
    for (token, expected) in cases {
        assert_eq!(type_of(&p, token), *expected, "{token}");
    }
}

#[test]
fn prefix_operators_have_their_result_types() {
    check_operators(&[("typeof n", "string"), ("void n", "undefined"), ("!n", "boolean"), ("delete t", "boolean"), ("-n", "-1"), ("-m", NUMBER), ("~big", "bigint"), ("m++", NUMBER)]);
}

#[test]
fn binary_operators_follow_their_operand_types() {
    check_operators(&[("m - 1", NUMBER), ("m ** 2", NUMBER), ("big - big", "bigint"), ("big + big", "bigint"), ("s + m", "string"), ("m + t", "string"), ("m + big", "-"), ("m < 3", "boolean"), ("big < big", "boolean")]);
}

#[test]
fn logical_operators_and_conditionals_join_their_branches() {
    check_operators(&[("m === 3 && s", "-"), ("n ?? \"z\"", "1 | \"z\""), ("m > 1 ? \"x\" : \"y\"", "\"x\" | \"y\""), ("m > 1 ? 1 : 1", "1")]);
    assert!(type_of(&project(OPERATORS), "t || \"x\"").starts_with("string"));
}

#[test]
fn a_conditional_with_a_literal_of_the_other_branch_type_keeps_the_primitive() {
    check_operators(&[("m > 1 ? m * 2 : 0", NUMBER), ("m > 1 ? \"x\" : t", "string"), ("m > 1 ? 1 : 2", "1 | 2")]);
}

#[test]
fn literals_and_assertions_have_their_types() {
    check_operators(&[
        ("[1, \"a\"]", "(number | string)[]"),
        ("[]", "-"),
        ("{ a: 1, b: [true] }", "{ a: number; b: boolean[]; }"),
        ("m as unknown", "unknown"),
        ("t!", "string"),
        ("`x${m}`", "string"),
        ("/re/", "RegExp"),
        ("10n", "bigint"),
        ("m = 5", "5"),
        ("(m, t)", "string"),
    ]);
}

#[test]
fn an_optional_parameter_and_an_optional_property_may_be_undefined() {
    let unit = "interface Entry { id?: string; name: string }
function read(entry: Entry, mark?: number) {
  return [entry.id, entry.name, mark];
}
";
    let p = project(unit);
    assert_eq!(type_of(&p, "entry.id"), "string | undefined");
    assert_eq!(type_of(&p, "entry.name"), "string");
    assert_eq!(type_of(&p, "mark"), "number | undefined");
    let arrow = project("const g = (a: string, extra?: [string]) => [extra];\n");
    assert_eq!(type_of(&arrow, "extra"), "[string] | undefined");
}

#[test]
fn a_call_takes_the_type_of_an_overload_and_never_of_the_implementation_signature() {
    let unit = "function pick(a: string): string;
function pick(a: number): number;
function pick(a: any): any { return a; }
const text = pick(\"x\");
const count = pick(1);
function plain(a: any): number { return 1; }
const one = plain(2);
";
    let p = project(unit);
    assert_eq!(type_of(&p, "pick(\"x\")"), "string");
    assert_eq!(type_of(&p, "pick(1)"), NUMBER);
    assert_eq!(type_of(&p, "plain(2)"), NUMBER);
    // no overload takes a boolean, and the `any` of the implementation is not an overload
    let unit = "function pick(a: string): string;
function pick(a: number): number;
function pick(a: any): any { return a; }
const flag = true;
const odd = pick(flag);
";
    assert_ne!(type_of(&project(unit), "pick(flag)"), "any");
}

#[test]
fn a_name_destructured_from_a_typed_parameter_has_no_type_of_the_whole_parameter() {
    let unit = "interface Options { id: string; size: number }
function describe({ id, size }: Options, [first]: string[], plain: Options) {
  return [id, size, first, plain];
}
";
    let p = project(unit);
    let facts = p.answer(UNIT, &["plain"]);
    assert_eq!(facts.type_of(&span(unit, "plain")).map(|ty| ty.display()).as_deref(), Some("Options"));
    for name in ["id", "size", "first"] {
        let facts = p.answer(UNIT, &[name]);
        let shown = facts.type_of(&span(unit, name)).map(|ty| ty.display());
        assert_ne!(shown.as_deref(), Some("Options"), "{name}");
        assert_ne!(shown.as_deref(), Some("string[]"), "{name}");
    }
}

#[test]
fn leaves_a_union_or_unknown_unjudged_after_a_test_of_the_name_may_have_narrowed_it() {
    for (unit, token, expected) in [
        ("function f(pid: number | undefined) { return pid; }", "pid", "number | undefined"),
        ("function f(pid: number | undefined) { if (!pid) return 0; return pid; }", "pid", "number"),
        ("function f(a: number | undefined) { return a !== undefined ? a : 0; }", "a", "number"),
        ("function f(a: number | undefined) { return a && a; }", "a", "number"),
        ("function f(v: unknown) { return typeof v === \"number\" ? v : 0; }", "v", "number"),
        ("function f(v: unknown) { return v; }", "v", "unknown"),
        ("function f(n: number) { if (n > 1) return 1; return n; }", "n", NUMBER),
        ("function f(a: any) { if (a) return a; return a; }", "a", "any"),
        ("function f(pid: number | undefined) { if (pid) { return 1; } return () => pid; }", "pid", "number | undefined"),
    ] {
        assert_eq!(type_of(&project(unit), token), expected, "{unit}");
    }
}

#[test]
fn a_name_counts_as_tested_only_under_a_condition_a_ternary_a_logical_or_comparing_operator_not_or_typeof() {
    for (unit, expected) in [
        ("function f(pid: number | undefined) { const b = pid ? 1 : 0; return pid; }", "number | undefined"),
        ("function f(pid: number | undefined) { const b = !pid; return pid; }", "-"),
        ("function f(pid: number | undefined) { const b = -pid; return pid; }", "number | undefined"),
        ("function f(pid: number | undefined) { return pid === 1; }", "number | undefined"),
        ("function f(pid: number[] | undefined) { const b = pid?.[0]; return pid; }", "number[] | undefined"),
    ] {
        assert_eq!(type_of(&project(unit), "pid"), expected, "{unit}");
    }
}

#[test]
fn a_number_written_without_a_leading_zero_is_a_number_type() {
    let unit = "const half = .25;\nlet widened = .75;\nconst held = [widened];\nconst neg = -.5;\nconst sum = half + 1;\nconst exp = .5e3;\nconst limit = 3 <= 2 + .125;\nconst boxed = .5.toFixed(1);\n";
    let p = project(unit);
    assert_eq!(type_of(&p, "half"), ".25");
    assert_eq!(type_of(&p, "[widened]"), "number[]");
    assert_eq!(type_of(&p, "-.5"), "-.5");
    assert_eq!(type_of(&p, "half + 1"), NUMBER);
    assert_eq!(type_of(&p, ".5e3"), ".5e3");
    assert_eq!(type_of(&p, "2 + .125"), NUMBER);
    assert_eq!(type_of(&p, ".5.toFixed(1)"), "string");
}

#[test]
fn a_test_of_a_name_holds_only_where_it_guards() {
    let union = "number | undefined";
    for (body, expected) in [
        ("if (total === done) { send(done); } use(total);", union),
        ("if (total === done) { send(done); } else { use(total); }", union),
        ("if (total === done) { return; } use(total);", union),
        ("if (total !== undefined) { send(total); } use(total);", union),
        ("if (total) { send(total); } else { send(0); } use(total);", union),
        ("const b = total ? 1 : 0; use(total);", union),
        ("if (total === done) { use(total); }", "-"),
        ("if (total !== done) { send(0); } else { use(total); }", "-"),
        ("if (total === undefined) { send(0); } else { use(total); }", "number"),
        ("if (total === undefined) { return; } use(total);", "number"),
        ("if (!total) { throw new Error(); } use(total);", "number"),
        ("if (total === undefined) { fail(); } use(total);", "number"),
        ("if (total === undefined) { switch (done) { default: return; } } use(total);", "-"),
        ("if (total === undefined) { try { return; } catch { throw new Error(); } } use(total);", "-"),
        ("if (total === undefined) { for (const n of [done]) { return n; } } use(total);", "-"),
        ("if (total === undefined) { while (true) { send(done); } } use(total);", "-"),
        ("if (total === undefined) { for (;;) { send(done); } } use(total);", "-"),
        ("if (total === undefined) { out: for (;;) { break out; } } use(total);", "-"),
        ("if (total === undefined) { switch (done) { case 1: send(done); } } use(total);", union),
        ("if (total === undefined) { for (const n of [done]) { [n].forEach((m) => { return m; }); } } use(total);", union),
        ("if (total === undefined) { total = 0; } use(total);", "-"),
        ("if (total !== undefined) { return; } else { send(0); } use(total);", "undefined"),
        ("while (total === undefined) { total = next(); } use(total);", "-"),
        ("assert(total !== undefined); use(total);", "-"),
        ("const known = total !== undefined; if (known) { use(total); }", "-"),
    ] {
        let unit = format!("declare function send(n: number | undefined): void; declare function fail(): never; function f(total: number | undefined, done: number) {{ {body} }}");
        assert_eq!(type_of(&project(&unit), "total"), expected, "{body}");
    }
}

#[test]
fn a_union_of_literals_is_never_once_every_member_is_ruled_out() {
    let shape = "type Shape = 'a' | 'b';";
    for (body, expected) in [
        ("switch (s) { case 'a': return 1; case 'b': return 2; default: use(s); }", "never"),
        ("switch (s) { case 'a': case \"b\": break; default: use(s); }", "never"),
        ("if (s === 'a') return 1; if (s === 'b') { return 2; } use(s);", "never"),
        ("if (s === 'a' || s === 'b') return 1; use(s);", "never"),
        ("switch (s) { case 'a': return 1; default: use(s); }", "\"b\""),
        ("switch (s) { case 'a': return 1; case 'b': default: use(s); }", "\"b\""),
        ("switch (s) { case 'a': return 1; case 'b': log(); default: use(s); }", "\"b\""),
        ("if (s === 'a') return 1; if (s === 'b') { log(); } use(s);", "-"),
        ("if (s === 'a') return 1; use(s);", "\"b\""),
    ] {
        let unit = format!("{shape} function f(s: Shape) {{ {body} }}");
        assert_eq!(type_of(&project(&unit), "s"), expected, "{body}");
    }
}

#[test]
fn a_name_has_the_members_that_the_tests_over_it_keep() {
    const SHAPES: &str = "interface Circle { kind: 'circle'; r: number } interface Square { kind: 'square'; side: number } type Shape = Circle | Square; ";
    const COLORS: &str = "enum Color { Red, Green } ";
    for (unit, token, expected) in [
        (format!("{SHAPES}function f(s: Shape) {{ if (s.kind === 'circle') {{ return 0; }} return s; }}"), "s", "Square"),
        (format!("{SHAPES}function f(s: Shape) {{ return s.kind !== 'circle' ? 0 : s; }}"), "s", "Circle"),
        (format!("{SHAPES}function f(s: Shape) {{ switch (s.kind) {{ case 'circle': return s.r; default: return s; }} }}"), "s", "Square"),
        (format!("{SHAPES}function f(s: Shape) {{ switch (s.kind) {{ case 'circle': case 'square': return 1; default: return s; }} }}"), "s", "never"),
        (format!("{SHAPES}function f(s: Shape) {{ const round = s.kind === 'circle'; return round ? s : 0; }}"), "s", "-"),
        (format!("{COLORS}function f(c: Color) {{ if (c === Color.Red || c === Color.Green) {{ return 1; }} return c; }}"), "c", "never"),
        (format!("{COLORS}function f(c: Color) {{ if (c !== Color.Red) {{ return 1; }} return c; }}"), "c", "-"),
        ("function f(v: string | null) { if (v !== null) { return 1; } return v; }".to_owned(), "v", "null"),
        ("function f(v: string | number | undefined) { if (v !== undefined && typeof v !== 'string') { return v; } return 1; }".to_owned(), "v", "number"),
        ("function f(v: 'a' | 'b' | 'c') { if (v !== 'c') { return v; } return 1; }".to_owned(), "v", "\"a\" | \"b\""),
        ("function f(v: string | number) { if (v === 'a') { return v; } return 1; }".to_owned(), "v", "\"a\""),
        ("class Cat { purr() {} } function f(v: unknown) { if (v instanceof Cat) { return v; } return 1; }".to_owned(), "v", "Cat"),
        ("interface Cat { purr(): void } function isCat(v: unknown): v is Cat { return true; } function f(v: unknown) { if (!isCat(v)) { return 1; } return v; }".to_owned(), "v", "Cat"),
        ("function f(v: unknown) { if (check(v)) { return v; } return 1; }".to_owned(), "v", "-"),
        ("function f(v: number | undefined) { if (v === undefined) { v = 1; } return v; }".to_owned(), "v", "-"),
        ("function f(v: any) { if (v instanceof Promise) { return v; } return 1; }".to_owned(), "v", "Promise"),
        ("function f(v: any) { if (v) { return v; } return 1; }".to_owned(), "v", "any"),
        ("function f(v: any) { if (v instanceof Object) { return v; } return 1; }".to_owned(), "v", "any"),
        ("function f(v: any) { if (v === 'a') { return v; } return 1; }".to_owned(), "v", "any"),
    ] {
        assert_eq!(type_of(&project(&unit), token), expected, "{unit}");
    }
}

#[test]
fn an_element_read_by_index_may_be_undefined_when_the_config_says_so() {
    let unit = "declare const names: string[];
declare const ages: { [name: string]: number };
declare const pair: [string, number];
const a = names[0];
const b = ages[a];
const c = pair[0];
const d = \"abc\"[1];
declare const loose: any[];
const e = loose[0];
";
    let tokens = ["names[0]", "ages[a]", "pair[0]", "\"abc\"[1]", "loose[0]"];
    let types = |option: bool| {
        let p = project(unit);
        let text = p.text(UNIT);
        let spans: Vec<_> = tokens.iter().map(|token| span(&text, token)).collect();
        let source = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, &text).unwrap();
        let facts = p.facts().with_index_option(Box::new(move |path| option && path == UNIT)).facts_of(&source, &spans, &[FactKind::Type].into());
        spans.iter().map(|at| facts.type_of(at).map_or_else(|| "-".to_owned(), |ty| ty.display())).collect::<Vec<_>>()
    };
    assert_eq!(types(false), ["string", "number", "string", "string", "any"]);
    assert_eq!(types(true), ["string | undefined", "number | undefined", "string", "string | undefined", "any"]);
}
