//! What one file writes about its own expressions, read without type facts.
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ScopeAnalysis};
use ward_analysis_engine::domain::check::{ScopeView, Visit, leaf_text, leaves, visits};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::checks::written::{Written, WrittenParameter};
use ward_lang_node::domain::scopes::NodeScopes;

const TS: AnalysisLanguage = AnalysisLanguage::TypeScript;
const JS: AnalysisLanguage = AnalysisLanguage::JavaScript;

fn read(language: AnalysisLanguage, code: &str) -> (SyntaxNode, ScopeView) {
    let path = if language == TS { "a.ts" } else { "a.js" };
    let unit = SourceUnit::new(path, language, code).expect("unit");
    let tree = match language {
        AnalysisLanguage::JavaScript => JavaScriptFrontend.parse(&unit).tree,
        _ => TypeScriptFrontend.parse(&unit).tree,
    };
    let analysis: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(Arc::new(|_: &BTreeSet<String>| BTreeSet::new())));
    let view = ScopeView::new(analysis.analyze(&unit, &tree), analysis);
    (tree, view)
}

/// The argument of each `probe(...)` call, in source order.
fn probes(tree: &SyntaxNode) -> Vec<Visit<'_>> {
    visits(tree, &|kind| kind == "singleExpression")
        .into_iter()
        .filter_map(|visit| {
            let [callee, arguments] = visit.node.children.as_slice() else { return None };
            let text: String = leaves(callee).iter().map(|leaf| leaf_text(leaf)).collect();
            if arguments.kind != "arguments" || text != "probe" {
                return None;
            }
            let found = visits(arguments, &|kind| kind == "singleExpression").into_iter().next()?;
            let mut ancestors = visit.ancestors.clone();
            ancestors.extend([visit.node, arguments]);
            Some(Visit { node: found.node, ancestors })
        })
        .collect()
}

fn types(language: AnalysisLanguage, code: &str) -> Vec<Option<String>> {
    let (tree, view) = read(language, code);
    let written = Written::new(&tree, Some(&view));
    probes(&tree).iter().map(|probe| written.type_of(probe.node, &probe.ancestors)).collect()
}

fn expect(language: AnalysisLanguage, code: &str, expected: &[&str]) {
    let found = types(language, code);
    let found: Vec<&str> = found.iter().map(|ty| ty.as_deref().unwrap_or("-")).collect();
    assert_eq!(found, expected, "{code}");
}

fn both(code: &str, expected: &[&str]) {
    expect(TS, code, expected);
    expect(JS, code, expected);
}

#[test]
fn literals_and_operators_have_their_type() {
    both(
        "probe('a'); probe(1); probe(10n); probe(true); probe(null); probe(undefined); probe(`x${y}`); \
         probe(typeof y); probe(!y); probe(y === 1); probe(y < 1); probe(-1); probe(void 0); probe(('a'));",
        &["string", "number", "bigint", "boolean", "null", "undefined", "string", "string", "boolean", "boolean", "boolean", "number", "undefined", "string"],
    );
    both("probe(y); probe(a + 1); probe({}); probe([]);", &["-", "-", "-", "-"]);
}

#[test]
fn a_never_reassigned_variable_has_the_type_of_its_value() {
    both(
        "const a = 'x'; let b = 1; let c = 1; c = 'x'; const d = a; probe(a); probe(b); probe(c); probe(d);",
        &["string", "number", "-", "string"],
    );
    both("var v = 1; var v = 'a'; probe(v); const { e } = o; probe(e); for (const s of xs) probe(s);", &["-", "-", "-"]);
}

#[test]
fn a_name_is_resolved_by_its_scope() {
    both(
        "const x = 'a'; function f(x) { probe(x); } probe(x); { const x = 1; probe(x); }",
        &["-", "string", "number"],
    );
}

#[test]
fn a_cycle_of_values_is_unknown() {
    both("const a = b; const b = a; probe(a); const c = [c, c, c, c, c, c, c, c]; probe(c);", &["-", "-"]);
}

#[test]
fn a_conditional_keeps_literals_and_an_array_widens_them() {
    both(
        "const k = flag ? 'a' : 'b'; probe(k); probe([k === 'a' ? 'x' : 'y']); probe([1, 2]); probe([1, 'a']); \
         probe(['a', true]); probe(flag ? 1 : other);",
        &["'a'|'b'", "string[]", "number[]", "(number|string)[]", "(string|boolean)[]", "-"],
    );
}

#[test]
fn annotations_of_names_and_parameters_are_written_types() {
    expect(
        TS,
        "function f(a: string[], b?: number, c: any, ...d: User[]) { probe(a); probe(b); probe(c); probe(d); } \
         const g = (e: Map<string, number> | null) => probe(e); declare const h: readonly string[]; probe(h); \
         try {} catch (i: unknown) { probe(i); } let j: () => void; probe(j);",
        &["string[]", "number|undefined", "any", "User[]", "Map<string,number>|null", "readonly string[]", "unknown", "()=>void"],
    );
    expect(JS, "function f(a, ...d) { probe(a); probe(d); }", &["-", "-"]);
}

#[test]
fn a_type_parameter_is_no_known_type() {
    expect(
        TS,
        "function f<T>(a: T, b: T[], c: T | string) { probe(a); probe(b); probe(c); probe(a as T); } \
         class K<V> { v: V; m(w: V) { probe(w); probe(this.v); } }",
        &["-", "T[]", "-", "-", "-", "-"],
    );
}

#[test]
fn aliases_of_the_file_are_written_out() {
    expect(
        TS,
        "type Names = Name[]; type Name = 'a' | 'b'; type Box<T> = T[]; type Loop = Loop; \
         function f(a: Names, b: Name[], c: Name | undefined, d: Box<string>, e: Loop) { probe(a); probe(b); probe(c); probe(d); probe(e); }",
        &["('a'|'b')[]", "('a'|'b')[]", "'a'|'b'|undefined", "Box<string>", "Loop"],
    );
    expect(TS, "import { Name } from 'x'; function g() { type Name = string; } function f(a: Name) { probe(a); }", &["Name"]);
}

#[test]
fn casts_and_assertions_give_the_written_type() {
    expect(
        TS,
        "declare const x: string | null; probe(x!); probe(y as string[]); probe(y as unknown as Foo); probe(x satisfies unknown); \
         probe('a' as const); const z = <number>q; probe(z);",
        &["string", "string[]", "Foo", "string|null", "string", "-"],
    );
}

#[test]
fn fields_of_the_class_are_read_through_this() {
    expect(
        TS,
        "class K { a: string[]; b = 1; c?: Foo; static d: number; #e: string = ''; g = 'x'; \
         constructor(private readonly f: Set<string>, h: number) { super(); } \
         m() { probe(this.a); probe(this.b); probe(this.c); probe(this.d); probe(this.#e); probe(this.g); probe(this.f); probe(this.h); \
         this.g = 2; [1].forEach(() => probe(this.a)); xs.forEach(function () { probe(this.a); }); } \
         static s() { probe(this.d); probe(this.a); } } probe(this.a);",
        &["string[]", "number", "Foo|undefined", "-", "string", "-", "Set<string>", "-", "string[]", "-", "number", "-", "-"],
    );
    expect(
        JS,
        "class K { a = []; b = 1; static s = 'x'; m() { probe(this.b); probe(this.s); } static n() { probe(this.s); probe(this.b); } }",
        &["number", "-", "string", "-"],
    );
}

#[test]
fn new_gives_the_class_with_its_written_arguments() {
    expect(
        TS,
        "class A {} probe(new A()); probe(new Set<string>()); probe(new Promise<void>(r)); probe(new Promise(r)); probe(new a.B());",
        &["A", "Set<string>", "Promise<void>", "Promise<unknown>", "-"],
    );
    both("function f(Ctor) { probe(new Ctor()); } probe(new Date);", &["-", "Date"]);
}

#[test]
fn standard_globals_count_only_when_the_file_declares_no_such_name() {
    both(
        "probe(Object.keys(o)); probe(Object.getOwnPropertyNames(o)); probe(JSON.stringify(o)); probe(String(o)); probe(Number(o)); \
         probe(parseInt(o)); probe(Boolean(o)); probe(Promise.all(o)); probe(Promise.resolve().then(f)); probe('a,b'.split(',')); \
         probe(o.split(','));",
        &["string[]", "string[]", "string", "string", "number", "number", "boolean", "Promise<unknown>", "Promise<unknown>", "string[]", "-"],
    );
    both(
        "const Object = mine; const Promise = other; function String() {} probe(Object.keys(o)); probe(Promise.all(o)); probe(String(o));",
        &["-", "-", "-"],
    );
}

#[test]
fn array_methods_keep_the_element_type() {
    both(
        "const a = ['x', 'y']; probe(a.slice(1)); probe(a.filter(Boolean)); probe(a.toSorted()); probe(a.sort()); probe(a.concat(['z'])); \
         probe(a.concat(1)); probe([...a]); probe(Array.from(a)); probe(a.map(n => n.length)); probe(a.map(() => 1)); \
         probe(a.map(n => { return 1; })); probe(Array.from(new Set()));",
        &["string[]", "string[]", "string[]", "string[]", "string[]", "-", "string[]", "string[]", "-", "number[]", "-", "-"],
    );
    expect(
        TS,
        "declare const s: Set<User>; probe([...new Set<string>()]); probe(Array.from(new Set<number>(x))); probe([...s]); \
         declare const a: ReadonlyArray<string>; probe(a.slice()); probe(a.map((n: string) => n)); probe(a.map((n): Id => n));",
        &["string[]", "number[]", "User[]", "string[]", "string[]", "Id[]"],
    );
}

#[test]
fn calls_of_the_file_give_their_written_result() {
    expect(
        TS,
        "function a(): string[] { return []; } async function b() {} declare function c<T>(x: T): T; function d() {} \
         function e(x: string): void; function e(x: any) {} const f = (): number => 1; let g = () => 1; g = h; \
         const i: (x: string) => boolean = j; function k(x): x is Foo {} \
         probe(a()); probe(b()); probe(c(1)); probe(d()); probe(e('')); probe(f()); probe(g()); probe(i('')); probe(k(1)); probe(z());",
        &["string[]", "Promise<unknown>", "-", "-", "-", "number", "-", "boolean", "boolean", "-"],
    );
    both("async function b() {} const c = async () => 1; probe(b()); probe(c());", &["Promise<unknown>", "Promise<unknown>"]);
}

#[test]
fn methods_of_the_enclosing_class_give_their_written_result() {
    expect(
        TS,
        "class K { a(): string { return ''; } async b() {} c<T>(x: T): T { return x; } get d(): string { return ''; } \
         m() { probe(this.a()); probe(this.b()); probe(this.c(1)); probe(this.d()); probe(this.z()); } }",
        &["string", "Promise<unknown>", "-", "-", "-"],
    );
    expect(JS, "class K { async b() {} m() { probe(this.b()); } }", &["Promise<unknown>"]);
}

#[test]
fn await_and_import_give_promises_and_their_values() {
    expect(
        TS,
        "declare const p: Promise<string[]>; async function f() { probe(await p); probe(await import('x')); probe(import('x')); }",
        &["string[]", "-", "Promise<unknown>"],
    );
    expect(JS, "probe(import('x'));", &["Promise<unknown>"]);
}

fn parameters(language: AnalysisLanguage, code: &str) -> Option<Vec<WrittenParameter>> {
    let (tree, view) = read(language, code);
    let written = Written::new(&tree, Some(&view));
    let probe = probes(&tree).pop().expect("a probe");
    written.parameters_of(probe.node)
}

fn parameter(type_text: Option<&str>, rest: bool, optional: bool) -> WrittenParameter {
    WrittenParameter { type_text: type_text.map(str::to_owned), rest, optional }
}

#[test]
fn the_parameters_of_a_function_of_the_file_are_read() {
    let expected = Some(vec![
        parameter(Some("string"), false, false),
        parameter(Some("number"), false, true),
        parameter(Some("any[]"), true, false),
    ]);
    assert_eq!(parameters(TS, "declare function f(a: string, b?: number, ...c: any[]): void; probe(f);"), expected);
    assert_eq!(parameters(TS, "const f = (a: string, b: number = 1, ...c: any[]) => 1; probe(f);"), expected);
    assert_eq!(parameters(TS, "const f = function (a: string, b?: number, ...c: any[]) {}; probe(f);"), expected);
    assert_eq!(parameters(TS, "const f: (a: string, b?: number, ...c: any[]) => void = g; probe(f);"), expected);
    let bare = Some(vec![parameter(None, false, false), parameter(None, false, true), parameter(None, true, false)]);
    assert_eq!(parameters(JS, "function f(a, b = 1, ...c) {} probe(f);"), bare);
    assert_eq!(parameters(JS, "const f = (a, b = 1, ...c) => 1; probe(f);"), bare);
    assert_eq!(parameters(JS, "const f = a => a; probe(f);"), Some(vec![parameter(None, false, false)]));
    assert_eq!(parameters(TS, "function f(this: Foo, { a }: Bar) {} probe(f);"), Some(vec![parameter(Some("Bar"), false, false)]));
}

#[test]
fn an_overloaded_reassigned_or_foreign_callee_has_no_parameters() {
    assert_eq!(parameters(TS, "function f(a: string): void; function f(a: any) {} probe(f);"), None);
    assert_eq!(parameters(JS, "let f = () => 1; f = g; probe(f);"), None);
    assert_eq!(parameters(TS, "import { f } from 'x'; probe(f);"), None);
    assert_eq!(parameters(TS, "const f: Handler = () => 1; probe(f);"), None);
}

#[test]
fn a_signature_names_its_type_parameters() {
    let (tree, view) = read(TS, "function f<T, U extends string>(a: T): T {} const g = <V,>(a: V) => a; probe(f); probe(g);");
    let written = Written::new(&tree, Some(&view));
    let signatures: Vec<_> = probes(&tree).iter().filter_map(|probe| written.signature_of(probe.node)).collect();
    assert_eq!(signatures[0].type_parameters, ["T", "U"]);
    assert_eq!(signatures[0].returns, None);
    assert_eq!(signatures[1].type_parameters, ["V"]);
}

#[test]
fn enums_and_declared_types_are_found_by_name() {
    let (tree, view) = read(TS, "enum E { A = 1, 'b c', C } enum F { X } enum F { Y } class K {} interface I {} type T = string;");
    let written = Written::new(&tree, Some(&view));
    assert_eq!(written.enum_members("E"), Some(vec!["A".to_owned(), "b c".to_owned(), "C".to_owned()]));
    assert_eq!(written.enum_members("F"), None);
    assert_eq!(written.enum_members("G"), None);
    assert!(written.is_declared_type("K") && written.is_declared_type("I"));
    assert!(!written.is_declared_type("T") && !written.is_declared_type("Date"));
}

#[test]
fn without_scopes_no_name_is_known() {
    let (tree, _) = read(TS, "const a = 'x'; probe(a); probe(Object.keys(o)); probe('a');");
    let written = Written::new(&tree, None);
    let found: Vec<_> = probes(&tree).iter().map(|probe| written.type_of(probe.node, &probe.ancestors)).collect();
    assert_eq!(found, [None, None, Some("string".to_owned())]);
}
