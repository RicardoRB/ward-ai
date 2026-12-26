//! Each form that tree-sitter reads only after a repair, next to each other one and next to usual
//! code: a repair must change nothing but its own form.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

const TYPESCRIPT: &[&str] = &[
    // Read after a repair.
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
    "export default abstract class { a = 1; }",
    CHECKED_INFER,
    JOINED_EXPORT,
    // Usual code.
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
    "const text = `${a as string} satisfies ${b}`;",
    "// type as const satisfies\nlet noted = /as|const/g;",
    "let short2 = a < b && c > d ? e! : f?.g;",
    "switch (a) { case 1: return_(); default: b(); }",
    "function overload(a: string): void;\nfunction overload(a: number): void;\nfunction overload(a: any) {}",
];

const JAVASCRIPT: &[&str] = &[
    // Read after a repair.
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
    // Usual code.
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
const NOT_READ: &[(&str, &str)] =
    &[(GENERIC_SIGNATURE, CHECKED_INFER), (GENERIC_SIGNATURE, JOINED_EXPORT), (CAST_BEFORE_TEMPLATE, CAST_BEFORE_TEMPLATE)];

/// The kind and text of every node, without the `;` tokens, the empty ends of statements and the
/// end of the file.
fn outline(node: &SyntaxNode, out: &mut Vec<String>) {
    let text = node.fields.get("text").map_or("", String::as_str);
    if ["';'", "eos", "comment"].contains(&node.kind.as_str()) || text == "<EOF>" {
        return;
    }
    out.push(format!("{} {text}", node.kind));
    node.children.iter().for_each(|child| outline(child, out));
}

/// The outline of the statements of `text`, without the nodes that hold them.
fn statements(text: &str, shape: impl Fn(&str) -> Result<SyntaxNode, (usize, usize)>) -> Result<Vec<String>, (usize, usize)> {
    let mut out = Vec::new();
    outline(&shape(text)?, &mut out);
    let first = out.iter().position(|line| line.starts_with("sourceElement ") || line.starts_with("statement ")).unwrap_or(0);
    Ok(out.split_off(first))
}

fn assert_pairs(forms: &[&str], shape: impl Fn(&str) -> Result<SyntaxNode, (usize, usize)>) {
    let alone: Vec<Vec<String>> = forms.iter().map(|form| statements(form, &shape).unwrap_or_else(|at| panic!("{at:?} in:\n{form}"))).collect();
    let mut wrong = Vec::new();
    for (first, first_alone) in forms.iter().zip(&alone) {
        for (second, second_alone) in forms.iter().zip(&alone) {
            let text = format!("{first}\n{second}\n");
            match statements(&text, &shape) {
                read if NOT_READ.contains(&(first, second)) => {
                    // A pair that is read again leaves the list.
                    if read.is_ok() {
                        wrong.push(format!("read, so take it out of NOT_READ:\n{text}"));
                    }
                }
                Ok(both) if both == [first_alone.as_slice(), second_alone].concat() => {}
                Ok(_) => wrong.push(format!("another tree:\n{text}")),
                Err(at) => wrong.push(format!("syntax error at {at:?}:\n{text}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{} pairs\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_typescript_repair_changes_only_its_own_form() {
    assert_pairs(TYPESCRIPT, |text| TypeScriptFrontend::shape_text(text, false));
}

#[test]
fn a_tsx_repair_changes_only_its_own_form() {
    assert_pairs(TYPESCRIPT, |text| TypeScriptFrontend::shape_text(text, true));
}

#[test]
fn a_javascript_repair_changes_only_its_own_form() {
    assert_pairs(JAVASCRIPT, JavaScriptFrontend::shape_text);
}
