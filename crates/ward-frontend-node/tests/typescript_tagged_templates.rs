//! Type arguments before a tagged template, the escapes only a tagged template allows, `using` as a
//! name and `await` before a parenthesis are valid code that tree-sitter alone rejects or misreads.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

/// The dump of `text` parsed as the unit `name`, or the number of syntax findings.
fn tree(name: &str, text: &str) -> Result<String, usize> {
    let typescript = name.ends_with(".ts") || name.ends_with(".tsx");
    let language = if typescript { AnalysisLanguage::TypeScript } else { AnalysisLanguage::JavaScript };
    let unit = SourceUnit::new(name, language, text).expect("unit");
    let parsed = if typescript { TypeScriptFrontend.parse(&unit) } else { JavaScriptFrontend.parse(&unit) };
    if !parsed.diagnostics.is_empty() {
        return Err(parsed.diagnostics.len());
    }
    let mut out = String::new();
    dump(&parsed.tree, 0, &mut out);
    Ok(out)
}

fn parsed(name: &str, source: &str) -> String {
    tree(name, source).unwrap_or_else(|count| panic!("{name}: {count} syntax findings in\n{source}"))
}

#[test]
fn type_arguments_before_a_tagged_template_are_one_call_with_type_arguments() {
    let sources = [
        "async function f() { await db.query<{ id: string }[]>`SELECT 1`; }\n",
        "async function f() { await db.query<Row[]>`SELECT 1`; }\n",
        "async function f() { await db.query<Row[][]>`SELECT 1`; }\n",
        "async function f() { await db.query<[Row, number]>`SELECT 1`; }\n",
        "async function f() { await db.query<Array<Row>>`SELECT 1`; }\n",
        "async function f() { await db.query<Row>`SELECT 1`; }\n",
        "async function f() { await db.query<Row[]>`SELECT ${id} AND ${name}`; }\n",
        "async function f() { await Promise.all([db.query<Array<Row>>`SELECT 1`, db.query<Row[]>`SELECT 2`]); }\n",
        "const q = tag<\n  { id: string }[]\n>`x`;\n",
    ];
    for name in ["m.ts", "m.tsx"] {
        for source in sources {
            let dump = parsed(name, source);
            assert!(dump.contains("typeArgumentList"), "{name}: no type arguments in\n{source}");
            assert!(dump.contains("templateStringLiteral"), "{name}: no template in\n{source}");
        }
    }
}

#[test]
fn a_tagged_template_with_type_arguments_keeps_its_substitutions() {
    let dump = parsed("m.ts", "const q = sql<Row[]>`a ${x} b`;\n");
    assert!(dump.contains("TemplateStringStartExpression"), "{dump}");
    assert!(dump.contains("typeArgumentList"), "{dump}");
}

#[test]
fn a_comparison_before_a_template_without_type_arguments_stays_a_comparison() {
    for source in [
        "const r = a < b && c > `x`;\n",
        "const r = a < b > c;\n",
        "const r = (a < b) > `x`;\n",
        "const s = `<div>`;\nconst t = `a<b>`;\n",
        "const f = (x: number) => `${x}`;\nconst g = () => `<p>`;\n",
    ] {
        let dump = parsed("m.ts", source);
        assert!(!dump.contains("typeArgumentList"), "type arguments in\n{source}\n{dump}");
    }
}

#[test]
fn broken_type_arguments_before_a_template_still_give_a_syntax_finding() {
    for source in ["const q = f<Row[]`x`;\n", "const q = f<Row[>`x` +;\n"] {
        assert!(tree("m.ts", source).is_err(), "{source}");
    }
}

#[test]
fn a_tagged_template_may_hold_escapes_that_an_untagged_template_rejects() {
    let sources = [
        "const p = String.raw`C:\\users\\me\\x`;\n",
        "const p = tag`\\unicode \\xyz \\1 \\01`;\n",
        "const p = String.raw`C:\\\\users`;\n",
    ];
    for name in ["m.ts", "m.tsx", "m.js", "m.jsx"] {
        for source in sources {
            let dump = parsed(name, source);
            assert!(dump.contains("templateStringLiteral"), "{name}: no template in\n{source}");
        }
    }
    assert!(tree("m.js", "const p = String.raw`C:\\users` +;\n").is_err());
}

#[test]
fn using_is_a_name_unless_a_name_follows_it() {
    let names = [
        "function f(using: string) { return using !== \"x\"; }\n",
        "const using = 1;\nconst r = using + 1;\n",
        "const r = using instanceof Object;\n",
        "const o = { using };\n",
    ];
    for name in ["m.ts", "m.tsx"] {
        for source in names {
            let dump = parsed(name, source);
            assert!(!dump.contains("usingDeclaration"), "{name}: declaration in\n{source}");
        }
        for source in ["using x = y;\n", "await using x = y;\n"] {
            let dump = parsed(name, source);
            assert!(dump.contains("usingDeclaration"), "{name}: no declaration in\n{source}");
        }
    }
}

/// The line before the first `'await'` token of a dump, without its indentation.
fn parent_of_await(dump: &str) -> String {
    let lines: Vec<&str> = dump.lines().collect();
    let at = lines.iter().position(|line| line.trim_start().starts_with("'await'")).expect("an await token");
    lines[at - 1].trim_start().to_owned()
}

#[test]
fn await_before_a_parenthesis_awaits_the_rest_of_the_expression() {
    let sources = [
        "await (c ? a : b).first();\n",
        "const x = await (c ? a : b).first();\n",
        "async function f() { return await (c).then((v) => v); }\n",
        "const x = await (a, b);\n",
    ];
    for name in ["m.mjs", "m.js", "m.ts"] {
        for source in sources {
            let dump = parsed(name, source);
            assert!(parent_of_await(&dump).starts_with("singleExpression"), "{name}: await is a name in\n{source}\n{dump}");
        }
    }
}

/// The dump lines of the escape atoms of `text` parsed as TypeScript.
fn escapes(text: &str) -> Vec<String> {
    let dump = parsed("m.ts", text);
    dump.lines().filter(|line| line.contains("TemplateStringEscapeAtom")).map(|line| line.trim().to_owned()).collect()
}

#[test]
fn an_escape_in_a_template_is_one_token_of_the_backslash_and_the_character_after_it() {
    let expected = ["TemplateStringEscapeAtom 1:13-1:14", "TemplateStringEscapeAtom 1:16-1:17"];
    assert_eq!(escapes("const a = `x\\ny\\\u{e9}z`;\n"), expected);
}

#[test]
fn a_modifier_in_a_signature_parameter_is_not_an_initializer() {
    for source in [
        "abstract class A { abstract m(readonly x: number, private y?: string): void; }\n",
        "declare module \"m\" { export function f(readonly x: number): void; }\n",
        "class A { m(this: A, override z: number) {} }\n",
    ] {
        let dump = parsed("m.ts", source);
        assert!(!dump.contains("initializer"), "{source}\n{dump}");
    }
}
