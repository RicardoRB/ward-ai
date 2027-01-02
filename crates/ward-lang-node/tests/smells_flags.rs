//! The boolean flag parameter check and the swallowed rejection check on small pieces of source
//! text: what each reads of a declaration, a call and a handler.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use std::collections::BTreeMap;
use ward_analysis_engine::domain::check::{ProjectCheck, RuleCheck};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::checks::smells::flag_parameter::FlagParameterCheck;
use ward_lang_node::domain::checks::smells::swallowed_rejection::SwallowedRejectionCheck;

/// The line, column and message of each finding of `check` on `text`; a `.js` path is JavaScript.
fn findings(check: &dyn RuleCheck, path: &str, text: &str) -> Vec<(usize, usize, String)> {
    let js = path.ends_with(".js");
    let language = if js { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
    let unit = SourceUnit::new(path, language, text).expect("a valid unit");
    let tree = if js { JavaScriptFrontend.parse(&unit).tree } else { TypeScriptFrontend.parse(&unit).tree };
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    for item in check.matches(&tree, &unit) {
        let span = item.span.expect("a span");
        found.push((span.start_line(), span.start_column(), item.message));
    }
    found
}

fn flagged(path: &str, text: &str) -> Vec<(usize, usize, String)> {
    across(&[(path, text)]).into_iter().map(|(_, line, column, message)| (line, column, message)).collect()
}

/// The path, line, column and message of each flag parameter of a project of these files.
fn across(files: &[(&str, &str)]) -> Vec<(String, usize, usize, String)> {
    let trees: BTreeMap<String, _> = files
        .iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(*path, AnalysisLanguage::TypeScript, *text).expect("a valid unit");
            ((*path).to_owned(), TypeScriptFrontend.parse(&unit).tree)
        })
        .collect();
    let found = FlagParameterCheck::new("flag {value}".to_owned()).project(&trees);
    found.into_iter().map(|item| {
        let span = item.span.expect("a span");
        (item.path, span.start_line(), span.start_column(), item.message)
    }).collect()
}

fn swallowed(path: &str, text: &str) -> Vec<(usize, usize, String)> {
    findings(&SwallowedRejectionCheck::new("dropped".to_owned()), path, text)
}

fn flag_in_body(body: &str) -> usize {
    flagged("a.ts", &format!("export function f(on: boolean) {{ {body} }}\nf(true);")).len()
}

#[test]
fn the_message_names_the_parameter_and_the_finding_sits_on_its_name() {
    let text = "export function f(a: string, enabled: boolean) { if (enabled) { go(a); } }\nf('x', false);";
    assert_eq!(flagged("a.ts", text), vec![(1, 30, "flag enabled".to_owned())]);
}

#[test]
fn every_function_with_a_tested_literal_flag_is_reported() {
    let text = "export function f(on: boolean) { if (on) { go(); } }\nexport function g(off: boolean) { if (off) { go(); } }\nf(true);\ng(false);";
    let names: Vec<String> = flagged("a.ts", text).into_iter().map(|found| found.2).collect();
    assert_eq!(names, vec!["flag on", "flag off"]);
}

#[test]
fn the_flag_may_come_first_and_the_literal_must_sit_at_its_position() {
    let head = "export function f(on: boolean, a: string) { if (on) { go(a); } }\n";
    assert_eq!(flagged("a.ts", &format!("{head}f(true, x);")).len(), 1);
    assert!(flagged("a.ts", &format!("{head}f(x, true);")).is_empty());
    assert!(flagged("a.ts", &format!("{head}f();")).is_empty());
}

#[test]
fn a_parameter_without_a_type_or_a_default_is_not_a_flag() {
    let text = "export function f(a, on: boolean) { if (on) { go(a); } }\nf(1, true);";
    assert_eq!(flagged("a.ts", text).len(), 1);
    assert!(flagged("a.ts", "export function f(on) { if (on) { go(); } }\nf(true);").is_empty());
}

#[test]
fn a_default_that_is_not_a_boolean_literal_is_not_a_flag() {
    for parameter in ["on = 1", "on = 'x'", "on = null", "on: string = 'x'", "on: number = 1", "on: boolean | null = true"] {
        let text = format!("export function f({parameter}) {{ if (on) {{ go(); }} }}\nf(true);");
        assert!(flagged("a.ts", &text).is_empty(), "{parameter}");
    }
    for parameter in ["on = true", "on = false", "on: boolean = true", "on: boolean"] {
        let text = format!("export function f({parameter}) {{ if (on) {{ go(); }} }}\nf(true);");
        assert_eq!(flagged("a.ts", &text).len(), 1, "{parameter}");
    }
}

#[test]
fn two_flags_are_left_alone_wherever_they_stand() {
    for parameters in ["a: boolean, b: boolean", "a = true, b: boolean", "a: boolean, x: string, b = false"] {
        let text = format!("export function f({parameters}) {{ if (a) {{ go(); }} }}\nf(true, false, true);");
        assert!(flagged("a.ts", &text).is_empty(), "{parameters}");
    }
}

#[test]
fn a_destructured_or_rest_parameter_has_no_flag_name() {
    assert!(flagged("a.ts", "export function f([on]: boolean) { if (on) { go(); } }\nf(true);").is_empty());
    assert!(flagged("a.ts", "export function f(...on: boolean[]) { if (on) { go(); } }\nf(true);").is_empty());
}

#[test]
fn the_flag_must_be_tested_as_a_whole_condition() {
    for body in ["return x ? on : 1;", "if (-on) { go(); }", "if (typeof on) { go(); }", "if (!on && x) { go(); }", "if (on, x) { go(); }", "go(obj.on);", "on;", "for (; on; ) { go(); }", "do { go(); } while (on);", "if (x) { go(on); }"] {
        assert_eq!(flag_in_body(body), 0, "{body}");
    }
    for body in ["return on ? 1 : 2;", "return !on ? 1 : 2;", "return x ? 1 : on ? 2 : 3;", "if (on) { go(); } else { stop(); }"] {
        assert_eq!(flag_in_body(body), usize::from(body != "return x ? 1 : on ? 2 : 3;"), "{body}");
    }
}

#[test]
fn a_flag_tested_in_nested_code_is_still_only_tested() {
    assert_eq!(flag_in_body("if (on) { items.forEach(() => { if (!on) { go(); } }); }"), 1);
    assert_eq!(flag_in_body("if (on) { items.forEach(() => { go(on); }); }"), 0);
}

#[test]
fn a_property_with_the_name_of_the_flag_is_not_a_use_of_the_flag() {
    assert_eq!(flag_in_body("if (on) { go(); } stop(obj.on);"), 0);
}

#[test]
fn exported_declarations_are_candidates_and_nested_ones_are_not() {
    let body = "{ if (on) { go(); } }";
    assert_eq!(flagged("a.ts", &format!("export default function f(on: boolean) {body}\nf(true);")).len(), 1);
    assert!(flagged("a.ts", &format!("export function outer() {{ function f(on: boolean) {body} f(true); }}")).is_empty());
    for exported in [
        format!("function f(on: boolean) {body}\nexport {{ f }};\nf(true);"),
        format!("export const f = (on: boolean) => {body};\nf(true);"),
    ] {
        assert_eq!(flagged("a.ts", &exported).len(), 1, "{exported}");
    }
}

#[test]
fn a_method_is_a_candidate_unless_it_is_private_or_a_hash_name() {
    let body = "{ if (on) { go(); } }";
    for modifier in ["", "public ", "protected ", "static "] {
        let text = format!("class A {{ {modifier}m(on: boolean) {body} }}\nA.m(true); a.m(true);");
        assert_eq!(flagged("a.ts", &text).len(), 1, "{modifier}");
    }
    assert!(flagged("a.ts", &format!("class A {{ private m(on: boolean) {body} }}\na.m(true);")).is_empty());
    assert!(flagged("a.ts", &format!("class A {{ #m(on: boolean) {body} }}\na.#m(true);")).is_empty());
}

#[test]
fn a_method_is_called_through_a_member_and_a_function_through_its_name() {
    let body = "{ if (on) { go(); } }";
    let method = format!("class A {{ m(on: boolean) {body} }}\n");
    assert!(flagged("a.ts", &format!("{method}m(true);")).is_empty());
    assert_eq!(flagged("a.ts", &format!("{method}a.m(true);")).len(), 1);
    assert_eq!(flagged("a.ts", &format!("{method}a?.m(true);")).len(), 1);
    assert!(flagged("a.ts", &format!("{method}a.n(true);")).is_empty());
    let function = format!("export function f(on: boolean) {body}\n");
    assert_eq!(flagged("a.ts", &format!("{function}f(true);")).len(), 1);
    assert!(flagged("a.ts", &format!("{function}a.f(true);")).is_empty());
    assert!(flagged("a.ts", &format!("{function}g(true);")).is_empty());
}

#[test]
fn only_a_literal_true_or_false_counts_as_the_argument() {
    let head = "export function f(a: string, on: boolean) { if (on) { go(a); } }\n";
    for call in ["f('x', true)", "f('x', false)"] {
        assert_eq!(flagged("a.ts", &format!("{head}{call};")).len(), 1, "{call}");
    }
    for call in ["f('x', 'true')", "f('x', !0)", "f('x', on)", "f('x', null)", "f('x', undefined)", "f('x')"] {
        assert!(flagged("a.ts", &format!("{head}{call};")).is_empty(), "{call}");
    }
}

#[test]
fn a_spread_before_the_flag_hides_its_position_but_one_after_it_does_not() {
    let head = "export function f(a: string, on: boolean) { if (on) { go(a); } }\n";
    assert!(flagged("a.ts", &format!("{head}f(...rest, true);")).is_empty());
    assert!(flagged("a.ts", &format!("{head}f('x', ...rest);")).is_empty());
    assert_eq!(flagged("a.ts", &format!("{head}f('x', true, ...rest);")).len(), 1);
    let first = "export function g(on: boolean, a: string) { if (on) { go(a); } }\n";
    assert_eq!(flagged("a.ts", &format!("{first}g(true, ...rest);")).len(), 1);
    assert!(flagged("a.ts", &format!("{first}g(...rest);")).is_empty());
}

#[test]
fn a_signature_without_a_body_hides_every_declaration_of_that_name() {
    let body = "{ if (on) { go(); } }";
    assert!(flagged("a.ts", &format!("export function f(on: boolean): void;\nexport function f(on: boolean, n = 1) {body}\nf(true);")).is_empty());
    assert!(flagged("a.ts", &format!("declare function f(on: boolean): void;\nexport function f(on: boolean) {body}\nf(true);")).is_empty());
    assert!(flagged("a.ts", &format!("abstract class A {{ abstract m(on: boolean): void; }}\nclass B {{ m(on: boolean) {body} }}\nb.m(true);")).is_empty());
    assert_eq!(flagged("a.ts", &format!("export function g(on: boolean): void;\nexport function f(on: boolean) {body}\nf(true);")).len(), 1);
}

#[test]
fn a_function_with_no_body_or_no_name_is_not_a_candidate() {
    assert!(flagged("a.ts", "export default function (on: boolean) { if (on) { go(); } }").is_empty());
    assert!(flagged("a.ts", "export declare function f(on: boolean): void;\nf(true);").is_empty());
}

#[test]
fn a_handler_that_ignores_its_error_and_yields_a_constant_is_reported_for_every_constant() {
    for constant in ["undefined", "null", "false", "void 0", "{}", "[]", "(null)", "((false))", "({})"] {
        let arrow = swallowed("a.ts", &format!("p.catch(() => {constant});"));
        let block = swallowed("a.ts", &format!("p.catch(function () {{ return {constant}; }});"));
        assert_eq!(arrow, vec![(1, 3, "dropped".to_owned())], "{constant}");
        assert_eq!(block, vec![(1, 3, "dropped".to_owned())], "{constant}");
    }
}

#[test]
fn a_constant_that_is_only_part_of_a_value_is_a_fallback() {
    for value in ["{ a: 1 }", "[1]", "(true)", "null || 1", "void 1", "!false", "(null, 1)", "'x'"] {
        assert!(swallowed("a.ts", &format!("p.catch(() => {value});")).is_empty(), "{value}");
    }
}

#[test]
fn an_empty_handler_swallows_whatever_its_parameters() {
    for handler in ["() => {}", "(e) => {}", "function () {}", "function (e) {}", "async () => {}", "() => { return; }"] {
        assert_eq!(swallowed("a.ts", &format!("p.catch({handler});")).len(), 1, "{handler}");
    }
}

#[test]
fn a_handler_that_does_anything_else_is_left_alone() {
    for handler in ["() => { go(); }", "() => { go(); return null; }", "() => { return null; go(); }", "() => { throw e; }", "() => { if (x) { return null; } }", "() => { const a = null; }"] {
        assert!(swallowed("a.ts", &format!("p.catch({handler});")).is_empty(), "{handler}");
    }
}

#[test]
fn a_comment_anywhere_in_the_handler_explains_the_choice() {
    for handler in ["() => { /* optional */ }", "() => { return null; /* optional */ }", "() => /* optional */ null"] {
        assert!(swallowed("a.ts", &format!("p.catch({handler});")).is_empty(), "{handler}");
    }
}

#[test]
fn only_a_call_of_a_member_named_catch_with_one_plain_argument_counts() {
    for call in ["catch(() => null)", "p.then(() => null)", "p.caught(() => null)", "p.catch(() => null, 1)", "p.catch(...hs)", "p.catch()", "p.catch"] {
        assert!(swallowed("a.ts", &format!("{call};")).is_empty(), "{call}");
    }
    assert_eq!(swallowed("a.ts", "a.b.catch(() => null);\na?.catch(() => null);").len(), 2);
}

#[test]
fn a_catch_continued_by_a_member_is_a_fallback_api_unless_it_is_a_promise_method() {
    for tail in ["then(f)", "catch(g)", "finally(h)"] {
        assert_eq!(swallowed("a.ts", &format!("p.catch(() => null).{tail};")).len(), 1, "{tail}");
    }
    for tail in ["parse(1)", "parse", "safeParse(1)"] {
        assert!(swallowed("a.ts", &format!("p.catch(() => null).{tail};")).is_empty(), "{tail}");
    }
    assert_eq!(swallowed("a.ts", "go(p.catch(() => null).x === 1, p.catch(() => null));").len(), 1);
}

#[test]
fn javascript_lists_the_argument_without_an_argument_list() {
    assert_eq!(swallowed("a.js", "p.catch(() => null);\np.catch(() => 1);\np.catch(() => null, 1);\np.catch();"), vec![(1, 3, "dropped".to_owned())]);
    assert_eq!(swallowed("a.js", "p.catch(function () {});").len(), 1);
}

#[test]
fn a_trailing_comma_does_not_make_a_second_argument() {
    assert_eq!(swallowed("a.ts", "p.catch(() => null,);"), vec![(1, 3, "dropped".to_owned())]);
    assert_eq!(swallowed("a.js", "p.catch(() => null,);"), vec![(1, 3, "dropped".to_owned())]);
}

/// Whether the flag of `library`, `src/lib.ts`, is reported when `caller` is the only other file.
fn reported_from(library: &str, caller: &str) -> bool {
    !across(&[("src/lib.ts", library), ("src/main.ts", caller)]).is_empty()
}

const NAMED: &str = "export function f(on: boolean) { if (on) { go(); } }";

#[test]
fn a_call_in_a_file_that_imports_the_function_counts() {
    for caller in [
        "import { f } from './lib';\nf(true);",
        "import { f as g } from './lib';\ng(false);",
        "import * as lib from './lib';\nlib.f(true);",
    ] {
        assert!(reported_from(NAMED, caller), "{caller}");
    }
    for caller in [
        "import { f } from './lib';\nf(x);",
        "import { g as f } from './lib';\nf(true);",
        "import { f } from './other';\nf(true);",
        "import { f } from './lib';\nfunction run(f: (on: boolean) => void) { f(true); }",
        "function f(on: boolean) {}\nf(true);",
        "other.f(true);",
    ] {
        assert!(!reported_from(NAMED, caller), "{caller}");
    }
}

#[test]
fn a_call_through_a_module_that_passes_the_name_on_counts() {
    for barrel in [
        "export * from './lib';",
        "export { f as g, f } from './lib';",
        "import { f } from './lib';\nexport { f };",
    ] {
        let found = across(&[("src/lib.ts", NAMED), ("src/index.ts", barrel), ("src/main.ts", "import { f } from './index';\nf(true);")]);
        assert_eq!(found.len(), 1, "{barrel}");
    }
}

#[test]
fn default_and_equals_exports_are_called_through_the_names_their_importers_choose() {
    for (library, caller) in [
        ("export default (on: boolean) => (on ? a : b);", "import pick from './lib';\npick(true);"),
        ("export default function (on: boolean) { if (on) { go(); } }", "import pick from './lib';\npick(true);"),
        ("export default function f(on: boolean) { if (on) { go(); } }", "import pick from './lib';\npick(true);"),
        ("export = (on: boolean) => (on ? a : b);", "import pick = require('./lib');\npick(true);"),
        ("function f(on: boolean) { return on ? a : b; }\nexport = f;", "import pick from './lib';\npick(true);"),
    ] {
        assert!(reported_from(library, caller), "{library}");
        assert!(!reported_from(library, &caller.replace("true", "x")), "{library}");
    }
    assert!(!reported_from(NAMED, "import pick from './lib';\npick(true);"));
}

#[test]
fn a_function_wrapped_in_a_call_is_checked_under_the_name_it_is_stored_in() {
    for library in [
        "export const f = memo((on: boolean) => (on ? a : b));",
        "export const f = memo(forwardRef(function (on: boolean) { return on ? a : b; }));",
        "export const f = debounce((on: boolean) => { if (on) { go(); } }, 100);",
    ] {
        assert!(reported_from(library, "import { f } from './lib';\nf(true);"), "{library}");
        assert_eq!(flagged("a.ts", &format!("{library}\nf(true);")).len(), 1, "{library}");
    }
    assert!(!reported_from("export const f = build(options, (on: boolean) => (on ? a : b));", "import { f } from './lib';\nf(true);"));
}

#[test]
fn a_method_is_called_through_an_imported_class() {
    let library = "export class Panel { show(on: boolean) { if (on) { go(); } } }";
    for body in [
        "new Panel().show(true);",
        "Panel.show(true);",
        "const panel = new Panel();\npanel.show(true);",
        "function run(panel: Panel) { panel.show(true); }",
        "class Screen { private panel = new Panel(); run() { this.panel.show(true); } }",
        "class Screen { constructor(private panel: Panel) {} run() { this.panel.show(true); } }",
    ] {
        assert!(reported_from(library, &format!("import {{ Panel }} from './lib';\n{body}")), "{body}");
    }
    for body in [
        "new Other().show(true);",
        "panel.show(true);",
        "function run(panel: Panel | Other) { panel.show(true); }",
        "function run(panel: Panel) {}\nfunction other(panel) { panel.show(true); }",
        "new Panel().hide(true);",
    ] {
        assert!(!reported_from(library, &format!("import {{ Panel }} from './lib';\n{body}")), "{body}");
    }
}

#[test]
fn a_call_of_what_a_constructor_call_returns_is_not_a_call_of_the_function() {
    assert_eq!(flag_in_body("if (on) { go(); }"), 1);
    assert!(flagged("a.ts", "export function f(on: boolean) { if (on) { go(); } }\nnew Factory()(true);").is_empty());
}

#[test]
fn a_module_that_passes_on_some_names_does_not_pass_on_the_others() {
    let found = across(&[
        ("src/lib.ts", NAMED),
        ("src/index.ts", "export { other } from './lib';"),
        ("src/main.ts", "import { f } from './index';\nf(true);"),
    ]);
    assert!(found.is_empty());
}

#[test]
fn an_export_list_names_the_top_level_declaration_and_no_other() {
    for library in [
        "export { f };\nfunction outer() { function f(on: boolean) { if (on) { go(); } } }",
        "export { g };\nfunction g() {}\nfunction f(on: boolean) { if (on) { go(); } }",
    ] {
        assert!(!reported_from(library, "import { f, g } from './lib';\nf(true);\ng(true);"), "{library}");
    }
    assert!(reported_from("export { f };\nfunction f(on: boolean) { if (on) { go(); } }", "import { f } from './lib';\nf(true);"));
}
