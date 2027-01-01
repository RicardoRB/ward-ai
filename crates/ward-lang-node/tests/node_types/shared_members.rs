//! The members facts of one declaration are one value for every span of its type, and they are
//! those of the declaration alone, whatever the type arguments or the place that asks (#1395).

use super::scenarios::{TypeProject, UNIT, project, span};
use std::sync::Arc;
use ward_analysis_api::domain::types::{CallTarget, FieldRef, TypeMembers, UnitTypeFacts};

const OTHER: &str = "src/other.ts";
const OTHER_TEXT: &str = "export interface Base { other(): string }
export class Same implements Base { there = 1; other(): string { return \"\"; } }
export class Shared extends Same { extra = \"\"; }
";

fn facts_of(project: &TypeProject, tokens: &[&str]) -> (Arc<UnitTypeFacts>, String) {
    (project.answer(UNIT, tokens), project.text(UNIT))
}

fn methods(list: &[CallTarget]) -> String {
    let method = |m: &CallTarget| {
        let parameters: Vec<String> = m.parameters.iter().map(|p| p.display()).collect();
        let owner = m.declaring_type.as_ref().map_or_else(|| "-".to_owned(), |owner| owner.display());
        let returns = m.return_type.as_ref().map_or_else(|| "-".to_owned(), |r| r.display());
        format!("{}{owner}.{}({}):{returns}", if m.is_static { "static " } else { "" }, m.name, parameters.join(","))
    };
    list.iter().map(method).collect::<Vec<_>>().join(" ")
}

fn fields(list: &[FieldRef]) -> String {
    let field = |f: &FieldRef| {
        let ty = f.ty.as_ref().map_or_else(|| "-".to_owned(), |ty| ty.display());
        format!("{}{}:{ty}{}", if f.is_static { "static " } else { "" }, f.name, f.annotations.concat())
    };
    list.iter().map(field).collect::<Vec<_>>().join(" ")
}

/// Methods, fields, ancestors, inherited methods and inherited fields; `-` for no members.
fn written(members: Option<&TypeMembers>) -> String {
    members.map_or_else(
        || "-".to_owned(),
        |m| {
            let ancestors: Vec<String> = m.ancestors.iter().map(|a| a.display()).collect();
            [methods(&m.methods), fields(&m.fields), ancestors.join(" "), methods(&m.inherited_methods), fields(&m.inherited_fields)].join(" | ")
        },
    )
}

/// The members of the last occurrence of each token.
fn check(project: &TypeProject, cases: &[(&str, &str)]) {
    let tokens: Vec<&str> = cases.iter().map(|(token, _)| *token).collect();
    let (facts, text) = facts_of(project, &tokens);
    for (token, expected) in cases {
        assert_eq!(written(facts.members_of(&span(&text, token))), *expected, "{token}");
    }
}

#[test]
fn spans_of_one_class_type_hold_one_value() {
    let unit = "class Svc { size = 1; run(): void { use(this); } }
declare const first: Svc;
declare const second: Svc;
const made = new Svc();
use(first);
use(second);
use(made);
";
    let tokens = ["this", "first", "second", "made"];
    let (facts, text) = facts_of(&project(unit), &tokens);
    let held: Vec<_> = tokens.iter().map(|token| facts.at(&span(&text, token)).members.clone().expect(token)).collect();
    assert!(held.iter().all(|members| Arc::ptr_eq(members, &held[0])));
}

#[test]
fn generic_classes_and_the_other_kinds_of_type_keep_their_members() {
    let unit = "import { Shared } from \"./other\";
class Box<T> { value!: T; get(): T { return this.value; } }
class Wide extends Box<string> { private secret = 1; protected guard(): void {} static make(): Wide { return new Wide(); } inside(): void { use(this); } }
interface Merged { first: string }
interface Merged { second: number }
interface Item { name: string }
interface Holder { item: Item }
type Alias = Item;
type Mapped<T> = { readonly [K in keyof T]: T[K] };
enum Level { Low, High }
class Orphan extends Missing {}
declare const text: Box<string>;
declare const count: Box<number>;
declare const wide: Wide;
declare const union: Item | Holder;
declare const both: Item & Holder;
declare const mapped: Mapped<Item>;
declare const indexed: Holder[\"item\"];
declare const alias: Alias;
declare const merged: Merged;
declare const level: Level;
declare const constructorOf: typeof Wide;
declare const orphan: Orphan;
declare const shared: Shared;
use(text, count, wide, union, both, mapped, indexed, alias, merged, level, constructorOf, orphan, shared);
";
    let generic = "Box.get():T | value:T |  |  | ";
    let wide = "Wide.guard():void static Wide.make():Wide Wide.inside():void | secret:number#no-function | Box<string> | Box.get():T | value:T";
    let shared = " | extra:string#no-function | Same Base | Same.other():string Base.other():string | there:number#no-function";
    check(
        &project(unit).file(OTHER, OTHER_TEXT),
        &[
            ("text", generic),
            ("count", generic),
            ("this", wide),
            ("wide", wide),
            ("union", "-"),
            ("both", "-"),
            ("mapped", "-"),
            ("indexed", "-"),
            ("alias", "-"),
            ("merged", " | first:string#no-function |  |  | "),
            ("level", " | static Low:Level.Low static High:Level.High |  |  | "),
            ("constructorOf", "-"),
            ("orphan", "-"),
            ("shared", shared),
        ],
    );
}

#[test]
fn types_of_one_name_in_two_namespaces_or_files_do_not_share() {
    let unit = "import { Same as Far } from \"./other\";
namespace A { export interface Base { a(): void } export interface T extends Base {} }
namespace B { export interface Base { b(): void } export interface T extends Base {} }
class Same { here = 1; }
declare const inA: A.T;
declare const inB: B.T;
declare const near: Same;
declare const far: Far;
use(inA, inB, near, far);
";
    check(&project(unit).file(OTHER, OTHER_TEXT), &[
        ("inA", " |  | Base | Base.a():void | "),
        ("inB", " |  | Base | Base.b():void | "),
        ("near", " | here:number#no-function |  |  | "),
        ("far", "Same.other():string | there:number#no-function | Base | Base.other():string | "),
    ]);
}

#[test]
fn an_object_type_written_in_place_has_its_own_members() {
    let unit = "declare const one: { size: number; grow(): void };
declare const two: { name: string };
use(one, two);
";
    check(&project(unit), &[
        ("one", "{ size: number; grow(): void; }.grow():void | size:number#no-function |  |  | "),
        ("two", " | name:string#no-function |  |  | "),
    ]);
}
