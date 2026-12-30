//! The unsafe return, assignment, call and member checks, and the confusing void check, with the
//! facts that the native resolver gives and the nodes that each check asks about.

use super::scenarios::{LIB, NodeFrontend, TypeProject, UNIT};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_lang_node::domain::checks::lint::{ConfusingVoidCheck, Typed, UnsafeAnyCheck, UnsafeSite};

const LIBRARY: &str = "interface Array<T> { length: number; [n: number]: T; }
interface PromiseLike<T> { then<R>(onfulfilled: (value: T) => R): PromiseLike<R>; }
interface Promise<T> { then<R>(onfulfilled: (value: T) => R): Promise<R>; }
interface Generator<T = unknown, TReturn = any, TNext = any> { next(): T; }
interface AsyncGenerator<T = unknown, TReturn = any, TNext = any> { next(): T; }
interface Iterator<T, TReturn = any> { next(): T; }
interface Iterable<T, TReturn = any> { first: T; }
interface IterableIterator<T, TReturn = any> { first: T; }
interface AsyncIterable<T, TReturn = any> { first: T; }
interface AsyncIterableIterator<T, TReturn = any> { first: T; }
interface String { length: number; }
interface Function {}
";

const SHARED: &str = "export type Json = any;
export type Opaque = unknown;
export type Loaded = Promise<any>;
export type Hook = (x: any) => any;
export type Typed = (x: any) => string;
export interface Reader { (x: number): any }
export interface Options { run(): any; read: () => string; nested: { get: Hook } }
export interface Named { id: string }
export declare const anyOf: () => any;
export declare function run(callback: () => any): void;
export declare function strict(callback: () => string): void;
export declare function each(callback: () => void): void;
export declare function build<T>(callback: () => T): T;
export declare function later(callback: () => Promise<any>): void;
export type Keys<T extends string[]> = { [k in T[number]]: k };
export type Checked<T> = { own: string[] } & (T extends object ? { more: string } : unknown);
export type Maybe<T> = T extends string ? any : T;
export type Html = string & Named;
export type Component<P = any> = { (props: P): Html | Promise<Html>; defaultProps?: P };
export declare class Runner { constructor(callback: Hook); start(callback: Reader): void; }
";

/// What stands before every case: a case is one line.
const PRELUDE: &str = "import { Keys, Checked, Maybe, Component, anyOf, run, strict, each, build, later, Runner, Json, Opaque, Loaded, Hook, Typed, Reader, Options, Named } from './shared';
import { Gone, gone } from './missing';
declare const v: any;
";

const LOAD: &str = "declare function load(): Promise<any>;\n";
const SAVE: &str = "declare function save(): Promise<void>;\n";

/// Whether the check reports anything in the unit, with the facts of the nodes it asks about.
fn reports(check: &dyn RuleCheck, code: &str) -> bool {
    reports_with(check, code, ("src/none.ts", ""))
}

/// As [`reports`], in a project with one more file.
fn reports_with(check: &dyn RuleCheck, code: &str, file: (&str, &str)) -> bool {
    reports_in(check, code, file, LIBRARY)
}

/// As [`reports_with`], over `library` as the library of the compiler.
pub(super) fn reports_in(check: &dyn RuleCheck, code: &str, file: (&str, &str), library: &str) -> bool {
    reports_under(check, code, file, library, false)
}

/// As [`reports_in`], with `strictBindCallApply` of the unit off when `bind_gives_any`.
pub(super) fn reports_under(check: &dyn RuleCheck, code: &str, (path, text): (&str, &str), library: &str, bind_gives_any: bool) -> bool {
    let project = TypeProject::default()
        .file(path, text)
        .file(UNIT, code)
        .file("src/shared.ts", SHARED)
        .file(&format!("{LIB}lib.d.ts"), "/// <reference lib=\"es5\" />\n")
        .file(&format!("{LIB}lib.es5.d.ts"), library);
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, code).expect("a unit");
    let tree = NodeFrontend.parse(&unit).tree;
    let need = check.needs();
    let mut spans = Vec::new();
    asked(&tree, &|kind| need.node_kinds.contains(kind), &mut spans);
    let facts = project.facts().with_bind_option(Box::new(move |path| bind_gives_any && path == UNIT)).facts_of(&unit, &spans, &need.facts);
    !check.matches_typed(&tree, &unit, &facts).is_empty()
}

fn asked(node: &SyntaxNode, wanted: &dyn Fn(&str) -> bool, found: &mut Vec<ward_analysis_api::domain::ir::Span>) {
    if wanted(node.kind.as_str()) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| asked(child, wanted, found));
}

pub(super) fn unsafe_any(site: UnsafeSite) -> Typed<UnsafeAnyCheck> {
    Typed::new(UnsafeAnyCheck::new(site, "m".to_owned()))
}

/// Each case, after the prelude, is silent or reported as `expected` says.
fn check_all(check: &dyn RuleCheck, expected: bool, cases: &[&str]) {
    let wrong: Vec<&&str> = cases.iter().filter(|case| reports(check, &format!("{PRELUDE}{case}")) != expected).collect();
    assert!(wrong.is_empty(), "reported should be {expected}: {wrong:#?}");
}

fn returns_silent(cases: &[&str]) {
    check_all(&unsafe_any(UnsafeSite::Return), false, cases);
}

fn returns_reported(cases: &[&str]) {
    check_all(&unsafe_any(UnsafeSite::Return), true, cases);
}

/// Each case, after `prelude`, has no unsafe argument, or has one, with the file-reading check.
pub(super) fn argument_silent(prelude: &str, cases: &[&str]) {
    let wrong: Vec<&&str> = cases.iter().filter(|case| reports(&unsafe_any(UnsafeSite::Argument), &format!("{prelude}{case}"))).collect();
    assert!(wrong.is_empty(), "reported: {wrong:#?}");
}

pub(super) fn argument_reports(prelude: &str, cases: &[&str]) {
    let wrong: Vec<&&str> = cases.iter().filter(|case| !reports(&unsafe_any(UnsafeSite::Argument), &format!("{prelude}{case}"))).collect();
    assert!(wrong.is_empty(), "not reported: {wrong:#?}");
}

/// Each case, after `prelude`, has no confusing `void` expression, or has one.
pub(super) fn void_silent(prelude: &str, cases: &[&str]) {
    let wrong: Vec<&&str> = cases.iter().filter(|case| reports(&Typed::new(ConfusingVoidCheck::new("m".to_owned())), &format!("{prelude}{case}"))).collect();
    assert!(wrong.is_empty(), "reported: {wrong:#?}");
}

pub(super) fn void_reports(prelude: &str, cases: &[&str]) {
    let wrong: Vec<&&str> = cases.iter().filter(|case| !reports(&Typed::new(ConfusingVoidCheck::new("m".to_owned())), &format!("{prelude}{case}"))).collect();
    assert!(wrong.is_empty(), "not reported: {wrong:#?}");
}

#[test]
fn a_return_the_function_declares_any_or_unknown_for_is_not_reported() {
    returns_silent(&[
        "async function a(): Promise<any> { return anyOf(); }",
        "async function b(): Promise<unknown> { return anyOf(); }",
        "async function c(): Promise<any> { const w: any = 1; return w; }",
        "async function d(): Promise<Json> { return v; }",
        "const e: () => Promise<any> = async () => { return v; };",
        "const f: () => any = () => { return v; };",
        "function g(): any { return v; }",
        "function g(): unknown { return v; }",
        "function g(): Opaque { return v; }",
    ]);
}

#[test]
fn a_return_into_a_declared_type_is_reported() {
    returns_reported(&[
        "async function h(): Promise<string> { return anyOf(); }",
        "async function i(): Promise<any[]> { return anyOf(); }",
        "async function j() { const w: any = 1; return w; }",
        "function k(): string { return anyOf(); }",
        "function p(): Promise<any> { return anyOf(); }",
        "async function q(): Promise<{ a: any }> { return v; }",
        "function r(): Named { return v; }",
        "class Box {} function s(): Box { return v; }",
        "function t<T>(): T { return v; }",
        "class C<T> { m(): T { return v; } }",
        "function u(): any[] { return v; }",
        "function outer() { interface Local { id: string } function inner(): Local { return v; } }",
        "class Promise<T> {} async function w(): Promise<any> { return v; }",
    ]);
}

#[test]
fn methods_getters_and_function_expressions_declare_their_own_result() {
    returns_silent(&[
        "class C { async m(): Promise<any> { return v; } }",
        "class C { get x(): any { return v; } }",
        "const o = { m(): unknown { return v; } };",
        "const o = { get x(): any { return v; } };",
        "const o = { async m(): Promise<Json> { return v; } };",
        "const x = (): any => { return v; };",
        "const y = function (): Json { return v; };",
        "const z = async function named(): Promise<any> { return v; };",
    ]);
    returns_reported(&[
        "class C { async m(): Promise<string> { return v; } }",
        "class C { get x(): string { return v; } }",
        "const o = { get x() { return v; } };",
        "const o = { m(): string { return v; } };",
        "const y = function () { return v; };",
        "function outer(): any { function inner() { return v; } }",
    ]);
}

#[test]
fn aliases_and_unions_that_hold_any_take_the_returned_value() {
    returns_silent(&[
        "async function a(): Loaded { return v; }",
        "type Later = Loaded; async function a(): Later { return v; }",
        "type Wrap<T> = Promise<T>; async function a(): Wrap<any> { return v; }",
        "type Either<T> = T | string; function a(): Either<any> { return v; }",
        "async function a(): PromiseLike<any> { return v; }",
        "function a(): any | string { return v; }",
        "function a(): string | unknown { return v; }",
        "async function a(): Promise<any> | string { return v; }",
        "async function a(): Promise<any | null> { return v; }",
        "function a(): Gone { return v; }",
        "async function a(): Promise<Gone> { return v; }",
        "function a(): Gone | string { return v; }",
    ]);
    returns_reported(&[
        "type Wrap<T> = Promise<T>; async function a(): Wrap<string> { return v; }",
        "type Name = string; function a(): Name { return v; }",
        "function a(): string | number { return v; }",
    ]);
}

#[test]
fn a_generator_returns_into_the_second_type_argument() {
    returns_silent(&[
        "function* a(): Generator<string, any> { return v; }",
        "async function* a(): AsyncGenerator<string, any> { return v; }",
        "function* a(): Generator<string> { return v; }",
        "function* a(): Iterator<string> { return v; }",
        "function* a(): Iterable<string> { return v; }",
        "function* a(): IterableIterator<string> { return v; }",
        "async function* a(): AsyncIterable<string> { return v; }",
        "async function* a(): AsyncIterableIterator<string> { return v; }",
        "class C { *m(): Generator<string, unknown> { return v; } }",
    ]);
    returns_reported(&[
        "async function* a(): AsyncGenerator<string, number> { return v; }",
        "function* a(): Generator<any, string> { return v; }",
    ]);
}

#[test]
fn a_function_without_a_result_takes_the_result_its_place_declares() {
    returns_silent(&[
        "const a: Hook = (x) => { return v; };",
        "const a: Reader = function (x) { return v; };",
        "class C { f: Hook = x => { return v; }; }",
        "const a = (() => { return v; }) as Hook;",
        "each(<Hook>(() => { return v; }));",
        "const a = ((x) => { return v; }) satisfies Hook;",
        "run(() => { return v; });",
        "later(async () => { return v; });",
        "new Runner(function () { return v; });",
        "declare const r: Runner; r.start((x) => { return v; });",
        "const o: Options = { run() { return v; }, read: () => '', nested: { get: () => '' } };",
        "const o: Options = { run: () => '', read: () => '', nested: { get: () => { return v; } } };",
        "const a: Hook[] = [(x) => { return v; }];",
        "function make(): Hook { return (x) => { return v; }; }",
        "let a: Hook; a = (x) => { return v; };",
        "function take(callback: Hook = (x) => { return v; }) {}",
    ]);
    returns_reported(&[
        "const a: Typed = (x) => { return v; };",
        "const a: () => Promise<any> = () => { return v; };",
        "strict(() => { return v; });",
        "each(() => { return v; });",
        "build(() => { return v; });",
        "run(function (): string { return v; });",
        "const a: Hook = (x): string => { return v; };",
        "const a: Hook = (x) => { const inner = () => { return v; }; return 1; };",
        "const o: Options = { run: () => '', read: () => { return v; }, nested: { get: () => '' } };",
        "const o = { run: () => { return v; } };",
        "const a = () => { return v; };",
    ]);
}

#[test]
fn a_type_the_parser_does_not_read_but_that_is_never_any_is_reported() {
    returns_reported(&[
        "class Box<X> {} function a<T extends object>(s: T): Box<keyof T> { return v; }",
        "class Tag<X> {} function b<A extends string>(a: A): Tag<`(${A})_x`> { return v; }",
        "class Tag<X> {} function b<T>(): Tag<T[\"shape\"]> { return v; }",
        "namespace ns { export class Tag<X> {} } function b<T>(): ns.Tag<T[\"a\"][\"b\"]> { return v; }",
        "function c<U extends string[]>(u: U): { [k in U[number]]: k } { return v; }",
        "type Own<T extends string[]> = { [k in T[number]]: k }; class C { get all(): Own<string[]> { return v; } }",
        "function d(): Keys<string[]> { return v; }",
        "type Own<T> = { own: string[] } & (T extends object ? { more: string } : unknown); function e<T>(): Own<T> { return v; }",
        "function e<T>(): Checked<T> { return v; }",
        "function f<T>(): T extends string ? { a: string } : { b: number } { return v; }",
        "function f<T>(): T extends string ? (x: T) => string : number { return v; }",
        "async function g<T>(): Promise<{ [k in keyof T]: string }> { return v; }",
        "class Box<X> {} async function g<T>(): Promise<Box<keyof T>> { return v; }",
        "function h<T>(): keyof T { return v; }",
        "function h<T>(): readonly (keyof T)[] { return v; }",
        "function h<T>(): { a: string } & keyof T { return v; }",
        "function h<T>(): <V>(x: keyof V) => V { return v; }",
        "function* h<T>(): Generator<string, keyof T> { return v; }",
    ]);
}

#[test]
fn a_type_the_parser_does_not_read_and_that_may_be_any_is_not_reported() {
    returns_silent(&[
        "function a<T>(): T extends string ? any : string { return v; }",
        "async function a<T>(): Promise<T extends string ? any : number> { return v; }",
        "function a<T>(): { [k in keyof T]: string } & any { return v; }",
        "function a<T>(): keyof T | unknown { return v; }",
        "function a<T>(): T[\"value\"] { return v; }",
        "const x = 1; function a(): typeof x { return v; }",
        "function a<T>(): T extends infer U ? U : never { return v; }",
        "function a<T>(): Gone<keyof T> { return v; }",
        "type Id<X> = X; function a<T>(): Id<keyof T> { return v; }",
        "function a(): Maybe<string> { return v; }",
        "function a<T>(): Gone & { [k in keyof T]: string } { return v; }",
    ]);
}

#[test]
fn an_any_initializer_of_a_type_the_parser_does_not_read_is_reported_unless_it_may_be_any() {
    let check = unsafe_any(UnsafeSite::Assignment);
    check_all(&check, true, &[
        "function f<T>() { const i: Checked<T> = { own: [] } as any; }",
        "type Own<T> = { own: string[] } & (T extends object ? { more: string } : unknown); function f<T>() { const i: Own<T> = v; }",
        "const i: Keys<string[]> = v;",
        "function f<T>() { const i: keyof T = v; }",
    ]);
    check_all(&check, false, &["const i: Maybe<string> = v;", "function f<T>() { const i: T[\"value\"] = v; }"]);
}

#[test]
fn the_call_signatures_of_intersections_bases_and_objects_give_the_context() {
    returns_reported(&[
        "const form: Component<{ a: string }> = (props) => { return v; };",
        "type F = ((p: string) => string) & { d?: string }; const f: F = (p) => { return v; };",
        "interface Base { (p: string): string } interface F extends Base {} const f: F = (p) => { return v; };",
        "class C<Args> { strict(func: Inner<Args>): Inner<Args> { return v; } } type Inner<A> = (...args: A[keyof A][]) => string;",
    ]);
    returns_silent(&[
        "type F = ((p: string) => any) & { d?: string }; const f: F = (p) => { return v; };",
        "interface Base { (p: string): any } interface F extends Base {} const f: F = (p) => { return v; };",
        "type O<T> = { run: () => any; k?: keyof T }; const o: O<string> = { run: () => { return v; } };",
        "type O<T> = { (p: T): any; k?: keyof T }; const f: O<string> = (p) => { return v; };",
    ]);
}

#[test]
fn an_argument_of_a_callee_that_intersects_function_types_takes_their_parameter() {
    returns_reported(&[
        "declare const o: { all: (<T>(u: string, p?: () => string) => T) & (<T>(p?: () => string) => T) }; o.all('u', () => { return v; });",
        "declare const f: ((u: string, p: () => string) => void) & ((p: () => string) => void); f(() => { return v; });",
        "declare const o: { all: ((u: string, p: { a: () => string }) => void) & ((p: { a: () => string }) => void) }; o.all('u', { a: () => { return v; } });",
    ]);
    returns_silent(&[
        "declare const f: ((u: string, p: () => any) => void) & ((p: () => any) => void); f(() => { return v; });",
        "declare const f: ((p: () => string) => void) & ((p: () => any) => void); f(() => { return v; });",
        "declare const f: ((p: () => string) => void) & Gone; f(() => { return v; });",
    ]);
}

#[test]
fn a_context_that_cannot_be_read_is_not_reported() {
    returns_silent(&[
        "const a: Gone = () => { return v; };",
        "gone(() => { return v; });",
        "new Gone(() => { return v; });",
        "const o: Gone = { run() { return v; } };",
        "const a = (() => { return v; }) as Gone;",
        "type Back<T> = (x: keyof T) => any; const a: Back<string> = (x) => { return v; };",
    ]);
}

#[test]
fn an_any_initializer_of_a_declaration_that_takes_it_is_not_reported() {
    let check = unsafe_any(UnsafeSite::Assignment);
    check_all(&check, false, &[
        "const x: Json = v;",
        "type Local = unknown; const x: Local = v;",
        "const x: any | string = v;",
        "const x: unknown | null = v;",
        "const x: Gone = v;",
        "const x: Gone[] | string | Gone = v;",
        "const x: any = v;",
    ]);
    check_all(&check, true, &[
        "const x: string = v;",
        "const x: any[] = v;",
        "const x: Promise<any> = v;",
        "const x: Named = v;",
        "function f<T>() { const x: T = v; }",
    ]);
}

#[test]
fn a_member_or_a_call_of_a_promise_of_any_is_safe_and_of_the_awaited_value_is_not() {
    let member = unsafe_any(UnsafeSite::Member);
    check_all(&member, false, &[
        &format!("{LOAD}load().then((x: any) => x);"),
        &format!("{LOAD}const t = load().then;"),
        "declare const u: unknown; u.name;",
        "declare const list: any[]; list.length;",
    ]);
    check_all(&member, true, &[
        &format!("{LOAD}async function f() {{ (await load()).name; }}"),
        "declare const j: Json; j.name;",
    ]);
    let call = unsafe_any(UnsafeSite::Call);
    check_all(&call, false, &[&format!("{LOAD}load().then((x: any) => x);"), "declare const u: unknown; u();"]);
    check_all(&call, true, &[
        &format!("{LOAD}async function f() {{ (await load())(); }}"),
        "declare const j: Json; j();",
    ]);
}

#[test]
fn a_promise_of_void_is_a_value_and_its_awaited_void_is_not() {
    let check = Typed::new(ConfusingVoidCheck::new("m".to_owned()));
    check_all(&check, false, &[
        &format!("{SAVE}const p = save();"),
        "declare function maybe(): void | string; const x = maybe();",
    ]);
    check_all(&check, true, &[
        &format!("{SAVE}async function f() {{ const x = await save(); }}"),
        "type Nothing = void; declare function stop(): Nothing; const x = stop();",
    ]);
}

/// Callees with type parameters of their own, written as the standard library writes them.
const GENERIC: &str = "\
declare function anyOf(): any;
interface List<T> { map<U>(callback: (value: T) => U, self?: any): U[]; }
declare const list: List<number>;
interface Deferred<T> {
    then<A = T, B = never>(done?: ((value: T) => A | PromiseLike<A>) | null | undefined, failed?: ((reason: any) => B | PromiseLike<B>) | null | undefined): Deferred<A | B>;
}
declare function request(url: string): Deferred<string>;
declare class Later<T> { constructor(run: () => T); }
declare function make<R>(options: { build: () => R }): R;
declare function fallback<R = any>(callback: () => R): R;
declare function bounded<R extends unknown>(callback: () => R): R;
declare function loose<R extends any = unknown>(callback: () => R): R;
declare function pair<A, B>(first: () => A, second: () => B): void;
declare class Bag<T> { each(callback: () => T): void; fold<U>(callback: (value: T) => U): U; }
declare const anys: Bag<any>;
declare const strings: Bag<string>;
declare function encode(value: any, replace?: (this: any, key: string, value: any) => any): string;
";

#[test]
fn a_type_parameter_of_the_callee_that_is_left_to_inference_declares_nothing() {
    let cases = [
        "list.map((n) => { return anyOf(); });",
        "request('/a').then((res) => { return anyOf(); });",
        "request('/a').then(null, (reason) => { return anyOf(); });",
        "new Later(() => { return anyOf(); });",
        "make({ build: () => { return anyOf(); } });",
        "make({ build() { return anyOf(); } });",
        "fallback(() => { return anyOf(); });",
        "bounded(() => { return anyOf(); });",
        "loose(() => { return anyOf(); });",
        "pair<any>(() => { return 1; }, () => { return anyOf(); });",
        "anys.fold((x) => { return anyOf(); });",
        "list.map<string>((n) => { return anyOf(); });",
        "request('/a').then<string>((res) => { return anyOf(); });",
        "new Later<string>(() => { return anyOf(); });",
        "make<string>({ build: () => { return anyOf(); } });",
        "strings.each(() => { return anyOf(); });",
    ];
    returns_reported(&cases.map(|case| format!("{GENERIC}{case}")).each_ref().map(String::as_str));
}

#[test]
fn a_type_argument_written_on_the_call_or_the_receiver_is_what_the_callback_gives() {
    let cases = [
        "list.map<any>((n) => { return anyOf(); });",
        "list.map<unknown>((n) => { return anyOf(); });",
        "request('/a').then<any>((res) => { return anyOf(); });",
        "new Later<any>(() => { return anyOf(); });",
        "make<any>({ build: () => { return anyOf(); } });",
        "make<any>({ build() { return anyOf(); } });",
        "pair<string, any>(() => { return ''; }, () => { return anyOf(); });",
        "anys.each(() => { return anyOf(); });",
        "encode({}, (k, v) => { return v; });",
        "gone(() => { return anyOf(); });",
    ];
    returns_silent(&cases.map(|case| format!("{GENERIC}{case}")).each_ref().map(String::as_str));
}

/// Overloaded callees, written as the standard library and a library of its own would.
const OVERLOADS: &str = "\
declare function anyOf(): any;
interface Items<T> {
    filter<S extends T>(guard: (value: T) => value is S, self?: any): S[];
    filter(test: (value: T) => unknown, self?: any): T[];
    find<S extends T>(guard: (value: T) => value is S, self?: any): S | undefined;
    find(test: (value: T) => unknown, self?: any): T | undefined;
    every<S extends T>(guard: (value: T) => value is S, self?: any): this is Items<S>;
    every(test: (value: T) => unknown, self?: any): boolean;
    some(test: (value: T) => unknown, self?: any): boolean;
}
declare const items: Items<number>;
declare function either(run: () => string): void;
declare function either(run: () => any): void;
declare function strict(run: () => string): void;
declare function strict(run: () => number): void;
declare function replace(text: string, by: string): void;
declare function replace(text: string, by: (found: string) => string): void;
declare function lost(run: () => string): void;
declare function lost(run: (value: Gone) => Gone): void;
declare function keyed(key: string, run: () => string): void;
declare function keyed(key: number, run: () => any): void;
interface Emitter { on(run: () => string): void; on(run: () => unknown): void; off(run: () => string): void; off(run: () => number): void; }
declare const emitter: Emitter;
declare class Either { constructor(run: () => string); constructor(run: () => any); }
declare class Strict { constructor(run: () => string); constructor(run: () => number); }
declare function options(value: { build: () => string }): void;
declare function options(value: { build: () => any }): void;
declare function typed<T>(run: () => T): void;
declare function typed<T>(run: () => any, seed: T): void;
declare function typed<T>(run: (value: T) => unknown): void;
";

#[test]
fn an_overload_that_takes_any_is_enough_when_the_one_that_applies_cannot_be_told() {
    let cases = [
        "items.filter((n) => { return anyOf(); });",
        "items.find((n) => { return anyOf(); });",
        "items.every((n) => { return anyOf(); });",
        "items.some((n) => { return anyOf(); });",
        "either(() => { return anyOf(); });",
        "lost(() => { return anyOf(); });",
        "keyed(1, () => { return anyOf(); });",
        "emitter.on(() => { return anyOf(); });",
        "new Either(() => { return anyOf(); });",
        "options({ build: () => { return anyOf(); } });",
        "typed<string>(() => { return anyOf(); });",
    ];
    returns_silent(&cases.map(|case| format!("{OVERLOADS}{case}")).each_ref().map(String::as_str));
}

#[test]
fn overloads_that_all_give_another_type_are_reported() {
    let cases = [
        "strict(() => { return anyOf(); });",
        "replace('a', () => { return anyOf(); });",
        "keyed('a', () => { return anyOf(); });",
        "emitter.off(() => { return anyOf(); });",
        "new Strict(() => { return anyOf(); });",
    ];
    returns_reported(&cases.map(|case| format!("{OVERLOADS}{case}")).each_ref().map(String::as_str));
}

#[test]
fn the_overloads_of_an_imported_function_are_all_judged() {
    let code = |name: &str| format!("import {{ {name} }} from './over';\ndeclare function anyOf(): any;\n{name}(() => {{ return anyOf(); }});");
    let over = "export declare function open(run: () => string): void;\nexport declare function open(run: () => any): void;\nexport declare function shut(run: () => string): void;\nexport declare function shut(run: () => number): void;\n";
    for (name, expected) in [("open", false), ("shut", true)] {
        let found = reports_with(&unsafe_any(UnsafeSite::Return), &code(name), ("src/over.ts", over));
        assert_eq!(found, expected, "{name}");
    }
}

/// Whether `return {} as any` under a declared `Promise<Recipe>` is reported, with `Recipe`
/// imported by `import` from a file of `text`.
pub(super) fn returns_any_for(text: &str, import: &str) -> bool {
    let code = format!("{import}\nexport async function make(): Promise<Recipe> {{ return {{}} as any; }}\n");
    reports_with(&unsafe_any(UnsafeSite::Return), &code, ("src/recipe.ts", text))
}
