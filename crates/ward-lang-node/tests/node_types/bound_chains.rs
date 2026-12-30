//! Facts that decide what a rule may say after `bind`, of a generic alias, of an optional chain, of
//! a name assigned in a loop or a closure, and of a callback given to an `any` callee.

use super::unsafe_any::{reports_in, unsafe_any};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_lang_node::domain::checks::lint::{
    BooleanLiteralCompareCheck, RestrictTemplateCheck, StrictBooleanCheck, TemplatePolicy, Typed, UnnecessaryAssertionCheck, UnsafeSite};

const LIBRARY: &str = "interface Array<T> { length: number; [n: number]: T; at(n: number): T | undefined; find(p: (x: T) => boolean): T | undefined; }
interface String { length: number; }
interface Promise<T> { then<R>(onfulfilled: (value: T) => R): Promise<R>; }
type Record<K extends string, T> = { [P in K]: T };
interface Function {
    apply(this: Function, receiver: any, list?: any): any;
    call(this: Function, receiver: any, ...rest: any[]): any;
    bind(this: Function, receiver: any, ...rest: any[]): any;
}
";

fn reports(check: &dyn RuleCheck, code: &str) -> bool {
    reports_in(check, code, ("src/none.ts", ""), LIBRARY)
}

/// Each case, after the prelude, is silent or reported as `expected` says.
fn check_all(check: &dyn RuleCheck, expected: bool, prelude: &str, cases: &[&str]) {
    let wrong: Vec<&&str> = cases.iter().filter(|case| reports(check, &format!("{prelude}{case}")) != expected).collect();
    assert!(wrong.is_empty(), "expected reported={expected}: {wrong:#?}");
}

fn template() -> Typed<RestrictTemplateCheck> {
    Typed::new(RestrictTemplateCheck::new(TemplatePolicy { kinds: Default::default(), allowed_types: Default::default() }, "m".to_owned()))
}

fn assertion() -> Typed<UnnecessaryAssertionCheck> {
    Typed::new(UnnecessaryAssertionCheck::new("m".to_owned()))
}

fn strict_boolean() -> Typed<StrictBooleanCheck> {
    Typed::new(StrictBooleanCheck::new("m".to_owned()))
}

const BOUND: &str = "declare function add(a: number): number; declare const session: { request(a: number): string };\n";

#[test]
fn what_bind_call_and_apply_give_is_unknown_and_not_any() {
    let call = unsafe_any(UnsafeSite::Call);
    check_all(&call, false, BOUND, &[
        "const f = session.request.bind(session); f(1);",
        "const f = session.request.bind(session, 1); f();",
        "const f = add.bind(null); f(1);",
    ]);
    check_all(&call, true, BOUND, &["declare const loose: Function; const f = loose.bind(null); f();"]);
    let assignment = unsafe_any(UnsafeSite::Assignment);
    check_all(&assignment, false, BOUND, &[
        "const x: string = session.request.call(session, 1);",
        "const x: string = session.request.apply(session, [1]);",
    ]);
    check_all(&assignment, true, BOUND, &["declare const loose: Function; const x: string = loose.call(null);"]);
}

const ALIASES: &str = "type Literal<L, B> = L | (B & Record<never, never>); type Tagged<B> = B & { readonly tag: unique symbol };\n";

#[test]
fn a_generic_alias_of_a_union_or_an_intersection_is_what_it_names() {
    check_all(&template(), false, ALIASES, &[
        "declare const a: Literal<'GET' | 'POST', string>; `${a}`;",
        "declare const a: Tagged<string>; `${a}`;",
        "declare const a: Tagged<string> | undefined; `${a ?? \"\"}`;",
        "declare const a: string & {}; `${a}`;",
        "type Token<T = any> = string | T; declare const a: Token; declare function f(x: Token): void; f(a);",
    ]);
    check_all(&template(), true, ALIASES, &[
        "declare const a: Tagged<{ b: number }>; `${a}`;",
        "declare const a: Literal<'x', { b: number }>; `${a}`;",
        "declare const a: { a: 1 } & { b: 2 }; `${a}`;",
    ]);
}

const CHAINS: &str = "interface O { s: boolean; o?: O; m(): boolean; f?(): boolean; }\ndeclare const here: O; declare const gone: O | undefined;\n";

#[test]
fn an_optional_chain_adds_undefined_only_after_what_may_be_missing() {
    check_all(&strict_boolean(), false, CHAINS, &[
        "if (here?.s) {}",
        "if (here?.m()) {}",
        "if (here?.o?.m() === true) {}",
        "declare const x: { b: { c: boolean } }; if (x?.b.c) {}",
        "declare const u: any; if (here) { u?.b; }",
    ]);
    check_all(&assertion(), false, CHAINS, &[
        "gone?.s as boolean;",
        "here.o?.s as boolean;",
        "gone?.o!.s as boolean;",
        "gone?.o!.o.s as boolean;",
        "gone?.o.s as boolean;",
        "here.f?.() as boolean;",
        "declare const t: [a: O, b?: O]; t[1]?.s as boolean;",
    ]);
    check_all(&assertion(), true, CHAINS, &["(gone?.o!).s as boolean;", "here!.o!.s as boolean;", "gone?.o! as O;"]);
    check_all(&strict_boolean(), true, CHAINS, &["if (gone?.s) {}", "if (here.o?.m()) {}", "if (gone?.o.s) {}"]);
}

#[test]
fn a_parameter_property_written_optional_may_be_missing_and_an_optional_any_stays_any() {
    let property = "class K { constructor(private readonly o?: { s: boolean }) {} m() { if (this.o?.s) {} } }";
    assert!(reports(&strict_boolean(), property));
    let defaulted = "class K { constructor(private readonly o: { s: boolean } = { s: true }) {} m() { if (this.o?.s) {} } }";
    assert!(!reports(&strict_boolean(), defaulted));
    let any = "class K { constructor(private readonly o?: any) {} m() { this.o.use(); } }";
    assert!(reports(&unsafe_any(UnsafeSite::Member), any));
}

#[test]
fn a_call_after_a_non_null_assertion_stays_in_the_optional_chain() {
    let called = "interface B { f(): boolean; n: B; s(): string; d: B; g(): B | undefined }\ndeclare const a: { b: B; d: B; g(): B | undefined } | undefined;\n";
    let compare = Typed::new(BooleanLiteralCompareCheck::new("m".to_owned()));
    check_all(&compare, false, called, &["if (a?.b!.f() === true) {}", "if (a?.b!.n.f() === true) {}", "if (a?.g()!.f() === true) {}"]);
    check_all(&assertion(), false, called, &["a?.b!.s() as string;", "a?.d!.s() as string;"]);
    check_all(&compare, true, called, &["if ((a?.b!).f() === true) {}", "if (a!.b!.f() === true) {}"]);
    check_all(&assertion(), true, called, &["(a?.b!).s() as string;"]);
}

const ASSIGNED: &str = "declare function next(): any; declare function on(): boolean; declare const list: number[];\n";

#[test]
fn an_assignment_later_in_a_loop_or_after_a_closure_undoes_a_test() {
    check_all(&assertion(), false, ASSIGNED, &[
        "function f(v: any) { if (typeof v === 'string') { while (on()) { v as string; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { do { v as string; v = next(); } while (on()); } }",
        "function f(v: any) { if (typeof v === 'string') { for (let i = 0; i < 3; i++) { v as string; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { for (const x of list) { v as string; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { v as string; v = next(); continue; } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { if (on()) { v = next(); continue; } v as string; } } }",
        "function f(v: any) { if (typeof v === 'number') { while (on()) { v as number; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { for (const x of list) { v as string; } v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { const g = () => v as string; v = next(); g(); } }",
        "function f(v: any) { if (typeof v === 'string') { const o = { m() { return v as string; } }; v = next(); o.m(); } }",
    ]);
    check_all(&assertion(), true, ASSIGNED, &[
        "function f(v: any) { while (typeof v === 'string') { v as string; v = next(); } }",
        "function f(v: any) { while (on()) { if (typeof v === 'string') { v as string; v = next(); } } }",
        "function f(v: any) { const g = () => { if (typeof v === 'string') { v as string; } }; v = next(); g(); }",
    ]);
}

#[test]
fn an_assignment_is_not_skipped_for_a_later_test_that_narrows_no_any() {
    check_all(&assertion(), false, ASSIGNED, &[
        "function f(v: any) { if (typeof v === 'string') { v = next(); if (v) { v as string; } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { if (v) { v as string; } v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { if (v.length > 2) { v as string; } v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { v && (v as string); v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { const g = () => { if (v !== 'x') { v as string; } }; v = next(); g(); } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { on() && v && (v as string); v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { v ? (v as string) : 2; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { while (v) { v as string; break; } v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { while (on()) { if (v === null) { return; } v as string; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { for (const x of list) { if (v === null) { return; } v as string; v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { const k = () => { if (v === null) { return; } v as string; }; v = next(); k(); } }",
        "function f(v: any) { if (typeof v === 'string') { for (const x of list) { v && (v as string); v = next(); } } }",
    ]);
    check_all(&assertion(), true, ASSIGNED, &[
        "function f(v: any) { if (typeof v === 'string') { if (v) { v as string; } v = next(); } }",
        "function f(v: any) { if (typeof v === 'string') { v = next(); if (typeof v === 'number') { v as number; } } }",
        "function f(v: any) { if (typeof v === 'string') { v = next(); if (typeof v === 'string') { v as string; } } }",
        "function f(v: any) { if (typeof v === 'string') { v = next(); if (v && typeof v === 'string') { v as string; } } }",
    ]);
}

#[test]
fn an_outer_test_is_undone_by_a_later_write_although_an_inner_one_narrows_too() {
    check_all(&assertion(), false, ASSIGNED, &[
        "function f(v: any) { if (typeof v === 'string') { while (on()) { if (typeof v === 'string' || typeof v === 'number') { v as string; } v = next(); } } }",
        "function f(v: any) { if (typeof v === 'string') { const g = () => { if (typeof v === 'string' || typeof v === 'number') { v as string; } }; v = next(); g(); } }",
    ]);
    check_all(&assertion(), true, ASSIGNED, &[
        "function f(v: any) { if (typeof v === 'string') { while (on()) { if (typeof v === 'number') { v as number; } v = next(); } } }",
    ]);
}

const CALLEES: &str = "declare const v: any; declare const client: any;\n";

#[test]
fn a_callback_given_to_an_any_callee_declares_no_result() {
    let returns = unsafe_any(UnsafeSite::Return);
    check_all(&returns, true, CALLEES, &[
        "client.on('a', () => { return v; });",
        "client.foo.bar<string>(() => { return v; });",
        "client(() => { return v; });",
        "client?.on(() => { return v; });",
        "client.on('a', { m() { return v; } });",
        "client.on([() => { return v; }]);",
        "client.on('a').then(() => { return v; });",
        "new client(() => { return v; });",
        "type M = any; declare const m: M; m.on(() => { return v; });",
        "const r = client.apply(null, []); r.then(() => { return v; });",
        "const r = client.x; r.then(() => { return v; });",
        "type M = any; declare const m: M | null; m!.on(() => { return v; });",
    ]);
    check_all(&returns, false, CALLEES, &["declare const gone: Missing; gone.on(() => { return v; });"]);
}
