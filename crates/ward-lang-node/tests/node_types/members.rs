//! Member access, calls, generics and the members of types through declared types, as the Java
//! `NativeNodeMemberFactsTest` and `NativeNodeMembersTest` check them.

use super::scenarios::{TypeProject, UNIT, project, span, type_of};
use ward_analysis_api::domain::types::{CallTarget, FieldRef, TypeKind};

const NUMBER: &str = "number";
const STRING: &str = "string";
const UNKNOWN: &str = "-";
const MEMBERS: &str = "interface Box<T> { value: T; list: T[]; get(): T; maybe?: T }
interface Named { name: string }
interface Person extends Named { age: number }
declare const box: Box<string>;
declare const maybeBox: Box<number> | null;
declare const tuple: [string, number];
declare const dict: { [k: string]: boolean };
declare const person: Person;
declare const shapes: { kind: 1 } | { kind: 2 };
declare const callback: (x: number) => string;
enum Level { Low, High }
declare class Svc { static make(): Svc; run(x: number): string; size: number; }
declare class Sub extends Svc {}
declare namespace NS { const size: number; function f(): string; }
declare function over(a: string): string;
declare function over(a: number): boolean;
declare function wrap<T>(v: T): T[];
declare function pair<A, B>(a: A, b: B): [A, B];
const later = async () => 1;
function noop() {}
function* numbers() { yield 1; }
const letters = function* () { yield 1; };
function pick(flag: boolean) { if (flag) { return 1; } return \"x\"; }
const g1 = numbers();
const g2 = letters();
const a1 = box.value;
const a2 = box.list[0];
const a3 = box.get();
const a4 = maybeBox?.value;
const a5 = tuple[1];
const a6 = dict[\"k\"];
const a7 = Level.High;
const a8 = Svc.make();
const a9 = new Sub().run(1);
const b1 = NS.size;
const b2 = NS.f();
const b3 = box.value.length;
const b4 = box.nope;
const b5 = over(1);
const b6 = over(\"a\");
const b7 = over(true);
const b8 = wrap(1);
const b9 = pair(1, \"a\");
const c1 = person.name;
const c2 = shapes.kind;
const c3 = callback(1);
const c4 = later();
const c5 = noop();
const c6 = pick(true);
const c7 = new Sub().size;
const c8 = maybeBox!.value;
";

fn check(cases: &[(&str, &str)]) {
    let p = project(MEMBERS);
    for (token, expected) in cases {
        assert_eq!(type_of(&p, token), *expected, "{token}");
    }
}

#[test]
fn members_come_from_declared_types_and_their_heritage() {
    check(&[
        ("box.value", STRING),
        ("box.list[0]", STRING),
        ("box.get()", STRING),
        ("box.value.length", NUMBER),
        ("person.name", STRING),
        ("new Sub().run(1)", STRING),
        ("new Sub().size", NUMBER),
        ("box.nope", UNKNOWN),
    ]);
}

#[test]
fn optional_chains_tuples_indexes_and_unions_keep_their_member_types() {
    check(&[("maybeBox?.value", "number | undefined"), ("maybeBox!.value", NUMBER), ("tuple[1]", NUMBER), ("dict[\"k\"]", "boolean"), ("shapes.kind", "1 | 2")]);
}

#[test]
fn static_members_enums_and_namespaces_are_values() {
    check(&[("Level.High", "Level.High"), ("Svc.make()", "Svc"), ("NS.size", NUMBER), ("NS.f()", STRING)]);
}

#[test]
fn calls_pick_overloads_and_infer_type_arguments() {
    check(&[("over(1)", "boolean"), ("over(\"a\")", STRING), ("over(true)", UNKNOWN), ("wrap(1)", "number[]"), ("pair(1, \"a\")", "[number, string]"), ("callback(1)", STRING)]);
}

#[test]
fn return_types_are_inferred_from_bodies() {
    check(&[("later()", "Promise<number>"), ("noop()", "void"), ("pick(true)", "number | string"), ("numbers()", UNKNOWN), ("letters()", UNKNOWN)]);
}

fn names(methods: &[CallTarget]) -> Vec<&str> {
    methods.iter().map(|method| method.name.as_str()).collect()
}

fn field_names(fields: &[FieldRef]) -> Vec<&str> {
    fields.iter().map(|field| field.name.as_str()).collect()
}

#[test]
fn methods_and_fields_are_split_and_supertype_members_are_inherited() {
    let unit = "interface Named { name: string; describe(): string; }
interface Shape extends Named { area(): number; }
declare const box: Shape;
declare const lit: { size: number; grow(): void };
const copy = box;
const other = lit;
";
    let facts = project(unit).answer(UNIT, &["box", "lit"]);

    let shape = facts.members_of(&span(unit, "box")).unwrap();
    assert_eq!(names(&shape.methods), ["area"]);
    assert!(shape.fields.is_empty());
    assert_eq!(names(&shape.inherited_methods), ["describe"]);
    assert_eq!(field_names(&shape.inherited_fields), ["name"]);

    let object = facts.members_of(&span(unit, "lit")).unwrap();
    assert_eq!(names(&object.methods), ["grow"]);
    assert_eq!(field_names(&object.fields), ["size"]);
    assert!(object.inherited_methods.is_empty());
}

#[test]
fn a_class_declares_its_own_to_string_and_its_call_target_owner() {
    let unit = "class Point { x = 1; toString(): string { return \"p\"; } }\ndeclare const point: Point;\nconst copy = point;\n";
    let facts = project(unit).answer(UNIT, &["point"]);

    let members = facts.members_of(&span(unit, "point")).unwrap();
    assert_eq!(names(&members.methods), ["toString"]);
    assert_eq!(members.methods[0].declaring_type.as_ref().unwrap().name, "Point");
    assert_eq!(field_names(&members.fields), ["x"]);
}

#[test]
fn a_type_without_a_known_declaration_has_no_members() {
    let unit = "declare const mystery: Missing;\n";
    assert!(project(unit).answer(UNIT, &["mystery"]).members_of(&span(unit, "mystery")).is_none());
}

#[test]
fn the_shape_of_an_enum_typed_value_is_an_enum() {
    let unit = "enum Color { Red, Green }\ndeclare const color: Color;\nconst copy = color;\n";
    let facts = project(unit).answer(UNIT, &["color"]);
    assert_eq!(facts.shape_of(&span(unit, "color")).map(|shape| shape.kind), Some(TypeKind::Enum));
}

#[test]
fn a_to_string_declared_by_an_ancestor_is_inherited_and_an_unresolved_base_is_unknown() {
    let unit = "class Base { toString(): string { return \"b\"; } }
class Child extends Base { x = 1; }
class Orphan extends Missing {}
declare const child: Child;
declare const orphan: Orphan;
const copy = child;
const other = orphan;
";
    let facts = project(unit).answer(UNIT, &["child", "orphan"]);
    assert_eq!(names(&facts.members_of(&span(unit, "child")).unwrap().inherited_methods), ["toString"]);
    assert!(facts.members_of(&span(unit, "orphan")).is_none());
}

#[test]
fn a_java_script_class_with_accessors_has_a_field_for_its_getter_and_a_method_for_each_method() {
    let path = "src/app.js";
    let unit = "class Counter {
  get total() { return 1; }
  set total(value) {}
  set only(value) {}
  bump() {}
}
const counter = new Counter();
const copy = counter;
";
    let facts = TypeProject::default().file(path, unit).answer(path, &["counter"]);
    let members = facts.members_of(&span(unit, "counter")).unwrap();
    assert_eq!(names(&members.methods), ["bump"]);
    assert_eq!(field_names(&members.fields), ["total"]);
}

#[test]
fn two_expressions_of_one_class_share_their_members_and_subclasses_keep_inherited() {
    let unit = "declare class Base { run(): string; }
declare class Svc extends Base { size: number; }
declare class Sub extends Svc {}
declare const firstSvc: Svc;
declare const secondSvc: Svc;
declare const sub: Sub;
use(firstSvc);
use(secondSvc);
use(sub);
";
    let facts = project(unit).answer(UNIT, &["firstSvc", "secondSvc", "sub"]);
    let first = facts.members_of(&span(unit, "firstSvc")).unwrap();
    let sub = facts.members_of(&span(unit, "sub")).unwrap();

    assert_eq!(Some(first), facts.members_of(&span(unit, "secondSvc")));
    assert_ne!(sub, first);
    assert!(names(&sub.inherited_methods).contains(&"run"));
    assert!(field_names(&sub.inherited_fields).contains(&"size"));
}

#[test]
fn a_class_that_extends_a_standard_error_is_known_by_its_ancestors_all_the_way_up() {
    let unit = "class Failure extends Error {}
class Refused extends Failure { code = 1; }
declare const failure: Refused;
const copy = failure;
";
    let facts = project(unit).answer(UNIT, &["failure"]);
    let members = facts.members_of(&span(unit, "failure")).unwrap();
    assert_eq!(field_names(&members.fields), ["code"]);
    assert_eq!(members.ancestors.iter().map(|ancestor| ancestor.name.as_str()).collect::<Vec<_>>(), ["Failure", "Error"]);
}

#[test]
fn a_constructor_parameter_with_an_access_modifier_is_a_field_of_the_class() {
    let unit = "class Account { constructor(public owner: string, private balance: number, plain: boolean) {} }
declare const account: Account;
const copy = account;
const who = account.owner;
";
    let p = project(unit);
    assert_eq!(type_of(&p, "account.owner"), STRING);
    let facts = p.answer(UNIT, &["account"]);
    let members = facts.members_of(&span(unit, "account")).unwrap();
    assert_eq!(field_names(&members.fields), ["owner", "balance"]);
}
