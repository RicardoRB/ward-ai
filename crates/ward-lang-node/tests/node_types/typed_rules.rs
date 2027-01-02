//! The unsafe argument and unnecessary assertion checks with the native type facts and the scopes
//! of the unit, over in-memory projects.
use super::scenarios::{LIB, TypeProject, UNIT};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::lint::{Typed, UnnecessaryAssertionCheck, UnsafeAnyCheck, UnsafeSite};
use ward_lang_node::domain::scopes::NodeScopes;

const LIBRARY: &str = "interface Array<T> { length: number; push(...items: T[]): number; [n: number]: T; }
interface Object { hasOwnProperty(key: string): boolean; }
interface ObjectConstructor { getPrototypeOf(o: any): any; readonly prototype: Object; }
declare var Object: ObjectConstructor;
interface Math { abs(x: number): number; }
declare var Math: Math;
interface Promise<T> { then<R>(onfulfilled: (value: T) => R): Promise<R>; }
interface PromiseConstructor { resolve<T>(value: T): Promise<T>; }
declare var Promise: PromiseConstructor;
interface String { length: number; }
interface Number { toFixed(digits?: number): string; }
interface Function {
    apply(this: Function, receiver: any, list?: any): any;
    call(this: Function, receiver: any, ...rest: any[]): any;
    bind(this: Function, receiver: any, ...rest: any[]): any;
}
interface CallableFunction extends Function {
    call<This, Args extends any[], Out>(this: (this: This, ...args: Args) => Out, receiver: This, ...args: Args): Out;
    apply<This, Args extends any[], Out>(this: (this: This, ...args: Args) => Out, receiver: This, args: Args): Out;
    bind<This>(this: This, receiver: ThisParameterType<This>): OmitThisParameter<This>;
}
";

fn spans(node: &SyntaxNode, kinds: &BTreeSet<String>, found: &mut Vec<Span>) {
    if kinds.contains(node.kind.as_str()) {
        found.push(node.span);
    }
    for child in &node.children {
        spans(child, kinds, found);
    }
}

/// The lines the check reports in `code`, with the facts the engine would ask for.
fn lines(check: &dyn RuleCheck, code: &str) -> Vec<usize> {
    let project = TypeProject::default()
        .file(UNIT, code)
        .file(&format!("{LIB}lib.d.ts"), "/// <reference lib=\"es5\" />\n")
        .file(&format!("{LIB}lib.es5.d.ts"), LIBRARY);
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, code).expect("a unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let need = check.needs();
    let mut found = Vec::new();
    spans(&tree, &need.node_kinds, &mut found);
    let facts = project.facts().facts_of(&unit, &found, &need.facts);
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(none));
    let views = UnitViews { scopes: Some(ScopeView::new(analysis.analyze(&unit, &tree), analysis)), ..UnitViews::default() };
    check.matches_typed_viewed(&tree, &unit, &facts, &views).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

fn argument(code: &str) -> Vec<usize> {
    lines(&Typed::new(UnsafeAnyCheck::new(UnsafeSite::Argument, "m".to_owned())), code)
}

fn assertion(code: &str) -> Vec<usize> {
    lines(&Typed::new(UnnecessaryAssertionCheck::new("m".to_owned())), code)
}

#[test]
fn an_any_argument_of_a_typed_parameter_is_reported() {
    assert_eq!(argument("declare const a: any;\nMath.abs(a);"), [2]);
    assert_eq!(argument("function take(n: number) {}\ndeclare const a: any;\ntake(a);"), [3]);
    assert_eq!(argument("class Box { constructor(n: number) {} }\ndeclare const a: any;\nnew Box(a);\nnew Box(null as any);"), [3, 4]);
    assert_eq!(argument("function all(...ids: number[]) {}\ndeclare const a: any;\nall(1, a);"), [3]);
    assert_eq!(argument("interface Options { id: string }\nfunction run(o: Options) {}\nrun({} as any);"), [3]);
    assert_eq!(argument("function two(x: number, y: number) {}\ndeclare const a: any;\ntwo(...a);"), [3]);
    assert_eq!(argument("class Svc { run(n: number) {} go(a: any) { this.run(a); } }"), [1]);
}

#[test]
fn an_any_argument_of_a_parameter_that_takes_it_is_not_reported() {
    assert_eq!(argument("const events: any[] = [];\ndeclare const message: any;\nevents.push(message);"), Vec::<usize>::new());
    assert_eq!(argument("function count(root: any) {}\ndeclare const a: any;\ncount(a);"), Vec::<usize>::new());
    assert_eq!(argument("function log(...args: any[]) {}\ndeclare const a: any;\nlog(1, a);"), Vec::<usize>::new());
    assert_eq!(argument("declare const a: any;\nObject.getPrototypeOf(a);"), Vec::<usize>::new());
    assert_eq!(argument("function expect<T>(actual: T) {}\ndeclare const a: any;\nexpect(a);"), Vec::<usize>::new());
    assert_eq!(argument("class Registry { add<S extends string>(entry: S) {} }\ndeclare const a: any;\nnew Registry().add(a);"), Vec::<usize>::new());
    assert_eq!(argument("class Box<T> { constructor(value: T) {} }\ndeclare const a: any;\nnew Box(a);"), Vec::<usize>::new());
    assert_eq!(argument("class Box<T> { list: T[] = []; fill(a: any) { this.list.push(a); } }"), Vec::<usize>::new());
    assert_eq!(argument("function f(x: number): void;\nfunction f(x: any): void;\nfunction f(x: any) {}\ndeclare const a: any;\nf(a);"), Vec::<usize>::new());
    assert_eq!(argument("function two(x: number, y: any) {}\ndeclare const a: any;\ndeclare const list: any[];\ntwo(...list, a);\ntwo(...a);"), Vec::<usize>::new());
}

#[test]
fn an_any_argument_of_an_unknown_signature_is_not_reported() {
    assert_eq!(argument("import { run } from './missing';\ndeclare const a: any;\nrun(a);"), Vec::<usize>::new());
    assert_eq!(argument("import { Options } from './missing';\nfunction run(n: Options) {}\ndeclare const a: any;\nrun(a);"), Vec::<usize>::new());
}

#[test]
fn a_call_declared_to_return_any_or_a_value_of_the_type_is_an_unnecessary_assertion() {
    assert_eq!(assertion("function merge(): any { return 1; }\nconst a = merge() as any;"), [2]);
    assert_eq!(assertion("namespace util { export function merge(): any { return 1; } }\nconst a = util.merge() as any;"), [2]);
    assert_eq!(assertion("async function load(): Promise<unknown> { return 1; }\nasync function f() { return (await load()) as unknown; }"), [2]);
    assert_eq!(assertion("function f(n: number) { return n as number; }"), [1]);
    assert_eq!(assertion("function f(data: any) { return data as any; }"), [1]);
}

#[test]
fn an_assertion_that_changes_the_type_is_not_reported() {
    let overloads = "class Enum { a = 1 }\nfunction make(v: string[]): Enum;\nfunction make(v: number): Enum;\nfunction make(v: any): Enum { return new Enum() as any; }\ndeclare const v: any;\nconst a = make(v) as any;";
    assert_eq!(assertion(overloads), Vec::<usize>::new());
    assert_eq!(assertion("function f() { return JSON.parse('1') as number; }"), Vec::<usize>::new());
    assert_eq!(assertion("class Foo {}\nconst a = new Foo() as any;\nconst b = 'a' as string;\nconst c = [1] as const;"), Vec::<usize>::new());
    assert_eq!(assertion("function f(x: string) { return x as unknown as number; }"), Vec::<usize>::new());
    assert_eq!(assertion("function f() { return (1 as any) as any as number; }"), Vec::<usize>::new());
}

#[test]
fn a_call_that_the_facts_type_any_through_the_body_of_an_overloaded_function_is_not_reported() {
    let code = "import * as util from './util';
class Palette<T> {}
function paint<const T extends readonly string[]>(tones: T): Palette<util.Mixed<T[number]>>;
function paint<const T extends util.Named>(tones: T): Palette<T>;
function paint(tones: any) { return new Palette() as any; }
export function repaint(wall: unknown) { return paint(Object.keys(wall)) as any; }";
    assert_eq!(assertion(code), Vec::<usize>::new());
}

#[test]
fn a_spread_any_is_reported_only_when_every_parameter_it_fills_asks_for_a_type() {
    assert_eq!(argument("function two(x: number, y: any) {}\ndeclare const a: any;\ntwo(...a);"), Vec::<usize>::new());
    assert_eq!(argument("function two<T>(x: number, y: T) {}\ndeclare const a: any;\ntwo(...a);"), Vec::<usize>::new());
}

/// A class whose static field holds a generic arrow, after the types it names.
const GENERIC_FIELD: &str = "type Label = { note?: string };
class Crate { static pack = <Goods extends unknown[]>(goods: Goods, label?: Label): Crate => { return new Crate(); };
  static both(a: any) { this.pack(a); this.pack([], a); } }
function wrap(value: string): any { return value; }
declare const list: any[];
declare const a: any;
";

#[test]
fn a_typed_parameter_of_a_generic_arrow_field_is_reported() {
    assert_eq!(argument(&format!("{GENERIC_FIELD}Crate.pack([], a);")), [3, 7]);
}

#[test]
fn a_type_parameter_of_a_generic_arrow_field_takes_an_any_argument() {
    let silent = GENERIC_FIELD.replace(" this.pack([], a);", "");
    assert_eq!(argument(&format!("{silent}Crate.pack(a);\nCrate.pack(list.map((item: any) => wrap('x')));")), Vec::<usize>::new());
}

#[test]
fn a_type_parameter_of_any_other_holder_of_a_generic_signature_takes_an_any_argument() {
    let holders = [
        "const o = { create: <T>(value: T): number => 1 };\no.create(a);",
        "const create: <T>(value: T) => void = (value) => {};\ncreate(a);",
        "interface Maker { create<T>(value: T): void; make: <U>(value: U) => void }\ndeclare const m: Maker;\nm.create(a);\nm.make(a);",
        "class Box { create = <T>(value: T): number => 1; }\nnew Box().create(a);",
    ];
    for holder in holders {
        assert_eq!(argument(&format!("declare const a: any;\n{holder}")), Vec::<usize>::new(), "{holder}");
    }
}

#[test]
fn the_this_parameter_of_the_library_takes_no_argument() {
    let code = "declare const parsed: any;
declare const args: any;
function run(value: string) {}
Object.prototype.hasOwnProperty.call(parsed, \"__proto__\");
run.call(parsed, \"x\");
run.apply(parsed, args);
run.bind(parsed);";
    assert_eq!(argument(code), Vec::<usize>::new());
}

#[test]
fn an_argument_after_a_this_parameter_is_matched_to_its_own_parameter() {
    let typed = "declare const a: any;
declare const w: Window;
interface Host { run(this: Host, first: any, second: number): void; }
declare const host: Host;
function free(this: Window, first: any, second: number) {}
host.run(1, a);
host.run(a, 1);
free(1, a);
free(a, 1);";
    assert_eq!(argument(typed), [6, 8]);
    let open = typed.replace("second: number", "second: any");
    assert_eq!(argument(&open), Vec::<usize>::new());
}

#[test]
fn a_this_parameter_counts_neither_for_the_arity_nor_for_the_rest_of_an_overload() {
    let code = "declare const a: any;
interface Pick { at(this: Pick, id: any): void; at(this: Pick, id: number, other: number): void; all(this: Pick, ...ids: number[]): void; }
declare const p: Pick;
p.at(a);
p.all(a);";
    assert_eq!(argument(code), [5]);
}

#[test]
fn a_callback_gets_the_types_of_the_parameters_after_the_expected_this() {
    let code = "declare function on(run: (this: Window, first: number, second: any) => void): void;
function need(value: number) {}
on((first, second) => { need(first); need(second); need(first as any); });";
    assert_eq!(argument(code), [3, 3]);
}
