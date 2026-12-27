//! TypeScript, TSX and JavaScript.

use crate::support::Forms;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

pub const TYPESCRIPT_REPAIRED: &[&str] = &[
    "const loaded = await load<typeof import('m')>();",
    "type Loaded = import('m').Shape<string>;",
    "export type * from 'm';",
    "interface Box<in out T> { a: T }",
    "import type from from 'm';",
    "import { type as } from 'm';",
    "import type short = b.c;",
    "abstract = 1;",
    "let using = 1; using = 2;",
    "type Pair = [string: A, number?: B];",
    "if (n < never.length) { a(); }",
    "class Keyed { static [key: string]: number; }",
    GENERIC_SIGNATURE,
    CAST_BEFORE_TEMPLATE,
    "declare const minus: 1\n-1;",
    DEFAULT_ABSTRACT,
    CHECKED_INFER,
    JOINED_EXPORT,
];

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

pub const JAVASCRIPT_REPAIRED: &[&str] = &[
    "[(a)] = b;",
    "let\nif (a) {}",
    "while (a) { if (b) break\n/c/.test(d) }",
    "import \"m\" with { type: \"json\" }\n[0];",
    "class Fields {\n  get\n  *a() {}\n}",
    "for (f() in a);",
    "for (using of of);",
    "f() = 1;",
    "export default function () {} function after() {}",
    "export * as function from \"m\";",
    "var html = 1 <!-- b c\n;",
    "undefined = 1;",
    "function named(yield) { return yield; }",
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

const GENERIC_SIGNATURE: &str = "interface Calls {\n  a: B\n  <T>(a: T): T\n}";
const CAST_BEFORE_TEMPLATE: &str = "let cast = b as T\n`c`;";
const CHECKED_INFER: &str = "type Inner<T> = T extends [infer U extends string ? 1 : 2] ? U : 0;";
const JOINED_EXPORT: &str = "export default function () {} function after() {}";

/// Pairs of rare forms that are still a syntax error (#1398).
pub const NOT_READ: &[(&str, &str)] =
    &[(GENERIC_SIGNATURE, CHECKED_INFER), (GENERIC_SIGNATURE, JOINED_EXPORT), (CAST_BEFORE_TEMPLATE, CAST_BEFORE_TEMPLATE)];

const TEMPLATE_WITH_CAST: &str = "const text = `${a as string} satisfies ${b}`;";
const DEFAULT_ABSTRACT: &str = "export default abstract class { a = 1; }";

/// Forms that read in pairs but not in one file (#1398).
pub const NOT_READ_TOGETHER: &[&[&str]] = &[&[CAST_BEFORE_TEMPLATE, DEFAULT_ABSTRACT, TEMPLATE_WITH_CAST]];

const CONTAINERS: &[&str] = &["program", "sourceElements"];

pub const TYPESCRIPT: Forms = Forms {
    repaired: TYPESCRIPT_REPAIRED,
    usual: TYPESCRIPT_USUAL,
    headers: &[],
    not_read: NOT_READ,
    other_tree: &[],
    not_read_together: NOT_READ_TOGETHER,
    containers: CONTAINERS,
};

pub const JAVASCRIPT: Forms = Forms {
    repaired: JAVASCRIPT_REPAIRED,
    usual: JAVASCRIPT_USUAL,
    headers: &[],
    not_read: &[],
    other_tree: &[],
    not_read_together: &[],
    containers: CONTAINERS,
};

#[test]
fn a_typescript_repair_changes_only_its_own_form() {
    TYPESCRIPT.assert_pairs(&|text| TypeScriptFrontend::shape_text(text, false));
}

#[test]
fn a_tsx_repair_changes_only_its_own_form() {
    TYPESCRIPT.assert_pairs(&|text| TypeScriptFrontend::shape_text(text, true));
}

#[test]
fn a_javascript_repair_changes_only_its_own_form() {
    JAVASCRIPT.assert_pairs(&JavaScriptFrontend::shape_text);
}

#[test]
fn every_typescript_form_together_reads_as_each_alone() {
    TYPESCRIPT.assert_together(&|text| TypeScriptFrontend::shape_text(text, false));
}

#[test]
fn every_tsx_form_together_reads_as_each_alone() {
    TYPESCRIPT.assert_together(&|text| TypeScriptFrontend::shape_text(text, true));
}

#[test]
fn every_javascript_form_together_reads_as_each_alone() {
    JAVASCRIPT.assert_together(&JavaScriptFrontend::shape_text);
}
