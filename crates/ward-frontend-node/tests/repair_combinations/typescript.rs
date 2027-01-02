//! TypeScript, TSX and JavaScript.

use crate::support::{Forms, examples_of};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

/// Forms beside the examples of the parser's repairs that need one of them.
const TYPESCRIPT_EXTRA: &[&str] = &[CAST_BEFORE_TEMPLATE];

pub const TYPESCRIPT_USUAL: &[&str] = &[
    "const kinds = ['a', 'b'] as const satisfies readonly Kind[];",
    "const table = { type: 'a', delete: f(), new: 1, as: 2, from: 3, in: 4, using } satisfies Table;",
    "const last = (a as const) satisfies B as C;",
    "a.delete(b); a.type = c.from(d).as; a.abstract();",
    "abstract class Shape { abstract area(): number; static readonly a = 1; get b() { return 1; } }",
    "import { type A, as as b, c as d, from } from 'm';",
    "import type { E } from 'm';",
    "import type F from 'm';",
    "export type { G } from 'm';",
    "function isText(a: unknown): a is string { return typeof a === 'string'; }",
    "type Keys = keyof typeof table; type Item = readonly string[]; let u: unique symbol;",
    "type Mapped = { readonly [K in keyof T]?: T[K] };",
    "type Bare = T extends (infer U)[] ? U : never;",
    "enum Level { Low = 1, High = 'type as' }",
    "namespace Space { export const a = 1; }",
    "for (const type of types) { if (type in a) continue; else break; }",
    "async function run() { await a; for await (const b of c) yield_(b); }",
    TEMPLATE_WITH_CAST,
    "// type as const satisfies\nlet noted = /as|const/g;",
    "let short2 = a < b && c > d ? e! : f?.g;",
    "switch (a) { case 1: return_(); default: b(); }",
    "function overload(a: string): void;\nfunction overload(a: number): void;\nfunction overload(a: any) {}",
];

/// Forms beside the examples of the parser's repairs that need one of them.
const JAVASCRIPT_EXTRA: &[&str] = &[
    "let\nif (a) {}",
    "import \"m\" with { type: \"json\" }\n[0];",
    "class Fields {\n  get\n  *a() {}\n}",
    "undefined = 1;",
    "a /*\n*/ b;",
];

pub const JAVASCRIPT_USUAL: &[&str] = &[
    "const table = { type: 'a', delete: f(), get: 1, set: 2, static: 3, async: 4, of: 5, let: 6 };",
    "a.delete(b); a.default = c.from(d).in; a.get(1).set(2);",
    "class Shape { #a = 1; static b = 2; get c() { return this.#a; } static async *d() { yield await e; } }",
    "import g, { h as i, default as j } from 'm';",
    "export { k as default, l };",
    "async function run() { await a; for await (const b of c) d(b); }",
    "function* make() { const a = yield 1; yield* b; }",
    "for (const type of types) { if (type in a) continue; else break; }",
    "outer: for (let n = 0, m = 'in'; n < 1; n++) { continue outer; }",
    "const text = `${a} let ${b}`;",
    "// let\nlet noted = /let|yield/g;",
    "const { p, q: [r = 1], ...s } = t;",
    "var quoted = \"<!-- a -->\"; n-->0;",
    "switch (a) { case 1: b(); default: c(); }",
    "try { a(); } catch { b(); } finally { c(); }",
];

const CAST_BEFORE_TEMPLATE: &str = "let cast = b as T\n`c`;";
const TEMPLATE_WITH_CAST: &str = "const text = `${a as string} satisfies ${b}`;";

const CONTAINERS: &[&str] = &["program", "sourceElements"];

/// The repaired forms of TypeScript; `tsx` adds those of `.tsx` files only.
pub fn typescript_repaired(tsx: bool) -> Vec<&'static str> {
    let only_tsx = if tsx { examples_of("tsx") } else { Vec::new() };
    [examples_of("typescript"), only_tsx, TYPESCRIPT_EXTRA.to_vec()].concat()
}

/// The repaired forms of JavaScript.
pub fn javascript_repaired() -> Vec<&'static str> {
    [examples_of("javascript"), JAVASCRIPT_EXTRA.to_vec()].concat()
}

pub fn typescript_forms<'a>(repaired: &'a [&'a str]) -> Forms<'a> {
    forms(repaired, TYPESCRIPT_USUAL)
}

pub fn javascript_forms<'a>(repaired: &'a [&'a str]) -> Forms<'a> {
    forms(repaired, JAVASCRIPT_USUAL)
}

fn forms<'a>(repaired: &'a [&'a str], usual: &'a [&'a str]) -> Forms<'a> {
    Forms { repaired, usual, headers: &[], not_read: &[], other_tree: &[], not_read_together: &[], containers: CONTAINERS }
}

#[test]
fn a_typescript_repair_changes_only_its_own_form() {
    typescript_forms(&typescript_repaired(false)).assert_pairs(&|text| TypeScriptFrontend::shape_text(text, false));
}

#[test]
fn a_tsx_repair_changes_only_its_own_form() {
    typescript_forms(&typescript_repaired(true)).assert_pairs(&|text| TypeScriptFrontend::shape_text(text, true));
}

#[test]
fn a_javascript_repair_changes_only_its_own_form() {
    javascript_forms(&javascript_repaired()).assert_pairs(&JavaScriptFrontend::shape_text);
}

#[test]
fn every_typescript_form_together_reads_as_each_alone() {
    typescript_forms(&typescript_repaired(false)).assert_together(&|text| TypeScriptFrontend::shape_text(text, false));
}

#[test]
fn every_tsx_form_together_reads_as_each_alone() {
    typescript_forms(&typescript_repaired(true)).assert_together(&|text| TypeScriptFrontend::shape_text(text, true));
}

#[test]
fn every_javascript_form_together_reads_as_each_alone() {
    javascript_forms(&javascript_repaired()).assert_together(&JavaScriptFrontend::shape_text);
}
