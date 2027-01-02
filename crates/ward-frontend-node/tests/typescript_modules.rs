//! Module syntax that the grammars do not read (#1388): `type` as a name in import and export
//! lists, attributes on re-exports, import phases, import types in parentheses and a tuple label
//! named `type`. Each form is compared with the plain form that stands at the same offsets.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_frontend_node::infrastructure::vue::script_view;

/// The dumps of `text` as TypeScript, and as JavaScript when `javascript` says it is valid there.
fn dumps(text: &str, javascript: bool) -> Vec<Vec<String>> {
    let typescript = TypeScriptFrontend::shape_text(text, false);
    let mut trees = vec![typescript];
    if javascript {
        trees.push(JavaScriptFrontend::shape_text(text));
    }
    trees
        .into_iter()
        .map(|tree| {
            let mut out = String::new();
            dump(&tree.unwrap_or_else(|at| panic!("syntax error at {at:?} in:\n{text}")), 0, &mut out);
            out.lines().map(str::to_owned).collect()
        })
        .collect()
}

/// The lines of the `kind` node and of all below it, without indentation.
fn subtree(tree: &[String], kind: &str) -> Vec<String> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let at = tree.iter().position(|line| line.trim_start().starts_with(kind)).unwrap_or_else(|| panic!("no {kind}"));
    let below = tree[at + 1..].iter().take_while(|line| indent(line) > indent(&tree[at]));
    std::iter::once(&tree[at]).chain(below).map(|line| line.trim_start().to_owned()).collect()
}

#[test]
fn type_is_a_name_in_import_and_export_lists() {
    let lists = [
        "{ type }", "{ type, }", "{ type, b }", "{ a, type }", "{ a, type, b }", "{ type as x }", "{ x as type }",
        "{ type as type }", "{ type as as }", "{ default as type }",
    ];
    for list in lists {
        for text in [format!("export {list};\n"), format!("export {list} from './m';\n"), format!("import {list} from './m';\n")] {
            let invalid = text.starts_with("import") && (list.contains("as as") || list.contains("default as type as"));
            if invalid {
                continue;
            }
            let javascript = !list.contains("as as }") || text.starts_with("export");
            for tree in dumps(&text, javascript) {
                assert!(!tree.iter().any(|line| line.contains("typeOnlyModifier")), "{text}");
            }
        }
    }
}

#[test]
fn a_type_modifier_in_an_export_list_stays_a_modifier() {
    for text in ["export { type T };\n", "export { type T as U };\n", "export { type as as x };\n", "export type { T };\n"] {
        for tree in dumps(text, false) {
            assert!(tree.iter().any(|line| line.contains("typeOnlyModifier")), "{text}");
        }
    }
}

#[test]
fn a_re_export_reads_the_attributes_as_an_import_does() {
    let clauses = ["with { type: \"json\" }", "with { type: \"json\", }", "assert { type: \"json\" }", "with {/* c */ \"a b\": \"}\", c: 'd' }"];
    let shapes = [("{ a }", "{ a }"), ("*", "a"), ("* as ns", "* as ns")];
    for clause in clauses {
        for (exported, imported) in shapes {
            // `export` and `import` are of one length, and `*` and `a` too: the clauses stand at one offset.
            let export = format!("export {exported} from \"m\" {clause};\nrun();\n");
            let import = format!("import {imported} from \"m\" {clause};\nrun();\n");
            // Each dialect names the word tokens of its grammar, so each is compared with its own.
            for (tree, expected) in dumps(&export, true).iter().zip(dumps(&import, true)) {
                assert_eq!(subtree(tree, "importAttributes"), subtree(&expected, "importAttributes"), "{export}");
            }
        }
    }
}

#[test]
fn attributes_need_no_semicolon_and_an_assert_on_the_next_line_is_a_call() {
    for text in ["export * from \"m\" with { type: \"json\" }\nrun()\n", "export * from \"m\"\nwith { type: \"json\" };\n"] {
        for tree in dumps(text, true) {
            assert_eq!(tree.iter().filter(|line| line.contains("importAttributes")).count(), 1, "{text}");
        }
    }
    let calls = [
        "import a from \"m\"\nassert(a)\n",
        "import \"m\"\nassert({ a })\n",
        "export * from \"m\" with { type: \"json\" };\nexport * from \"n\"\nassert(b)\n{ }\n",
        "const assert = 1\nexport * from \"m\" with { type: \"json\" };\nassert\n",
    ];
    for text in calls {
        for tree in dumps(text, true) {
            assert!(tree.iter().filter(|line| line.contains("importAttributes")).count() <= 1, "{text}");
            assert!(tree.iter().any(|line| line.contains("expressionStatement")), "{text}");
        }
    }
}

#[test]
fn an_import_phase_is_one_token_of_the_plain_import() {
    let forms = [
        ("import defer * as ns from './m';\n", "import       * as ns from './m';\n"),
        ("import source wasm from './m';\n", "import        wasm from './m';\n"),
    ];
    for (phased, plain) in forms {
        for (tree, expected) in dumps(phased, true).into_iter().zip(dumps(plain, true)) {
            // The block starts at the phase, so its own line differs.
            let token = |line: &&String| ["'defer'", "'source'"].iter().any(|word| line.trim_start().starts_with(word));
            let block = |line: &&String| !line.trim_start().starts_with("importFromBlock");
            assert_eq!(tree.iter().filter(token).count(), 1, "{phased}");
            let kept: Vec<&String> = tree.iter().filter(|line| !token(line)).filter(block).collect();
            assert_eq!(kept, expected.iter().filter(block).collect::<Vec<_>>(), "{phased}");
        }
    }
}

#[test]
fn a_dynamic_import_phase_parses_and_import_meta_stays() {
    for text in ["const a = () => import.defer('./m');\n", "const b = import.source('./m', { with: {} });\n"] {
        for tree in dumps(text, true) {
            assert!(tree.iter().any(|line| line.trim_start().starts_with("'import'")), "{text}");
            assert!(tree.iter().any(|line| line.trim_start().starts_with("'.'")), "{text}");
        }
    }
    for tree in dumps("const u = import.meta.url;\nimport defer * as ns from './m';\n", true) {
        assert_eq!(tree.iter().filter(|line| line.contains("importMetaExpression")).count(), 1);
    }
}

#[test]
fn a_default_import_named_after_a_phase_needs_no_repair() {
    let texts = [
        "import defer from './m';\n",
        "import source from './m';\n",
        "import defer, { a } from './m';\n",
        "import source, * as ns from './m';\n",
    ];
    for text in texts {
        for tree in dumps(text, true) {
            assert!(!tree.iter().any(|line| line.contains("'defer'") || line.contains("'source'")), "{text}");
        }
    }
    dumps("import type defer from './m';\nimport source from from './w';\n", false);
}

#[test]
fn an_import_type_may_stand_in_parentheses() {
    let types = [
        "(import('./x').Y)[]", "(import('./x').Y & { a: string[] })[]", "(import('./x').Y | null)[]", "(null | import('./x').Y)[]",
        "(typeof import('./x'))[]", "(import('./x').Y<string>)[]", "((import('./x').Y)[] | (import('./x').Z)[])[]",
        "Array<(import('./x').Y)[]>", "(import('./x').Y)", "(import('./x'))[]",
    ];
    for kind in types {
        let text = format!("type A = {kind};\nconst a = (import('./x'));\nasync function f() {{\n  return (await import('./x')).y;\n}}\n");
        let tree = &dumps(&text, false)[0];
        assert!(tree.iter().any(|line| line.contains("importType") || line.contains("'typeof'")), "{text}");
        // The two runtime imports stay calls.
        assert_eq!(tree.iter().filter(|line| line.trim_start().starts_with("arguments ")).count(), 2, "{text}");
    }
}

#[test]
fn a_tuple_label_may_be_type_in_a_type_argument_of_a_call() {
    for label in ["[type: string]", "[type?: string]", "[...type: string[]]", "[a: number, type: string]", "[type: string, b: number]"] {
        let text = format!("const emit = define<{{ copied: {label} }}>();\n");
        dumps(&text, false);
        let component = format!("<template><p /></template>\n<script setup lang=\"ts\">\n{text}</script>\n");
        let view = script_view(&component).expect("a script");
        assert!(view.typescript);
        dumps(&view.text, false);
    }
}

#[test]
fn a_reserved_word_is_a_name_in_an_import_or_export_list() {
    let texts = [
        ("export { a as do, b as if, c as null };\n", 6),
        ("export { if } from './m';\nexport { class as x, for, void as y } from './m';\n", 6),
        ("import { class as x, null as nil } from './m';\n", 2),
        ("import d, { delete as remove } from './m';\n", 1),
        ("import { using, as, in as within } from './m';\n", 3),
    ];
    for (text, names) in texts {
        for tree in dumps(text, true) {
            assert_eq!(tree.iter().filter(|line| line.contains("moduleExportName")).count(), names, "{text}");
        }
    }
    // The words around a list stay what they are.
    let mixed = "export { a as do };\nconst o = { n: null, f: function () { return new A(); } };\nif (o) { for (const k in o) { delete o[k]; } }\n";
    for tree in dumps(mixed, true) {
        for kind in ["ifStatement", "functionBody", "iterationStatement", "Literal"] {
            assert!(tree.iter().any(|line| line.to_lowercase().contains(&kind.to_lowercase())), "{kind}");
        }
    }
}

#[test]
fn using_and_as_are_names_where_no_declaration_or_type_follows() {
    for tree in dumps("const using = 1;\nusing.x;\nrun(using);\nusing;\n", true) {
        assert_eq!(tree.iter().filter(|line| line.contains("expressionStatement")).count(), 3);
    }
    let text = "let as: unknown;\nas = 1;\nconst f = async as => as;\nconst g = as as string;\n";
    for tree in dumps(text, false) {
        assert_eq!(tree.iter().filter(|line| line.trim_start().starts_with("'as'")).count(), 6, "{tree:#?}");
    }
}
