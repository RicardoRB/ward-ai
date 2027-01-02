//! The decisions of the smell checks (#1343) on small pieces of source text.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use std::collections::BTreeMap;
use ward_analysis_engine::domain::check::{ProjectCheck, RuleCheck};
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::checks::smells::commented_out_code::CommentedOutCodeCheck;
use ward_lang_node::domain::checks::smells::flag_parameter::FlagParameterCheck;
use ward_lang_node::domain::checks::smells::method_limit::MethodLimitCheck;
use ward_lang_node::domain::checks::smells::swallowed_rejection::SwallowedRejectionCheck;
use ward_lang_node::infrastructure::fragment::parse_fragment;

/// The unit and the tree of one file of source text.
fn parsed(path: &str, text: &str) -> (SourceUnit, SyntaxNode) {
    let js = path.ends_with(".js");
    let language = if js { AnalysisLanguage::JavaScript } else { AnalysisLanguage::TypeScript };
    let unit = SourceUnit::new(path, language, text).expect("a valid unit");
    let tree = if js { JavaScriptFrontend.parse(&unit).tree } else { TypeScriptFrontend.parse(&unit).tree };
    (unit, tree)
}

fn places(check: &dyn RuleCheck, path: &str, text: &str) -> Vec<(usize, usize)> {
    let (unit, tree) = parsed(path, text);
    check.matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| (span.start_line(), span.start_column())).collect()
}

fn found(path: &str, text: &str) -> Vec<(usize, usize)> {
    places(&SwallowedRejectionCheck::new("m".to_owned()), path, text)
}

#[test]
fn a_handler_that_yields_a_constant_is_reported_at_the_catch_name() {
    assert_eq!(found("a.ts", "p.catch(() => null);"), vec![(1, 3)]);
}

#[test]
fn a_handler_that_reads_its_error_is_left_alone() {
    assert!(found("a.ts", "p.catch((e) => e);\np.catch((e) => { return e; });").is_empty());
}

#[test]
fn a_handler_that_calls_something_or_names_a_function_is_left_alone() {
    assert!(found("a.ts", "p.catch(() => log());\np.catch(log);\np.catch(console.error);").is_empty());
}

#[test]
fn a_comment_in_the_handler_explains_the_choice() {
    assert!(found("a.ts", "p.catch(() => {\n  // optional\n});").is_empty());
}

#[test]
fn a_handler_with_two_statements_is_left_alone() {
    assert!(found("a.ts", "p.catch(() => { a = 1; return null; });").is_empty());
}

#[test]
fn a_method_named_catch_that_is_not_called_is_left_alone() {
    assert!(found("a.ts", "class Q { catch(h: () => void) {} }\nconst c = q.catch;").is_empty());
}

#[test]
fn a_call_with_two_arguments_is_left_alone() {
    assert!(found("a.ts", "p.catch(() => null, 1);").is_empty());
}

#[test]
fn a_fallback_value_is_not_a_dropped_error() {
    assert!(found("a.ts", "p.catch(() => 'x');\np.catch(() => 0);\np.catch(() => true);").is_empty());
}

#[test]
fn a_catch_that_a_member_access_continues_is_a_fallback_api_unless_it_is_a_promise_method() {
    assert!(found("a.ts", "s.catch(() => null).safeParse(1);").is_empty());
    assert_eq!(found("a.ts", "p.catch(() => null).then(f);\np.catch(() => null).finally(g);").len(), 2);
}

#[test]
fn the_javascript_tree_is_read_the_same_way() {
    assert_eq!(found("a.js", "p.catch(function (_) { return; });\np.catch(e => e);"), vec![(1, 3)]);
}

fn counts_of(path: &str, text: &str, max: usize) -> Vec<String> {
    let (unit, tree) = parsed(path, text);
    MethodLimitCheck::new(max, "{value}/{max}".to_owned()).matches(&tree, &unit).into_iter().map(|found| found.message).collect()
}

#[test]
fn a_class_over_the_limit_reports_its_count_and_limit() {
    assert_eq!(counts_of("a.ts", "class A { a() {} b() {} c() {} }", 2), vec!["3/2"]);
}

#[test]
fn a_class_at_the_limit_is_left_alone() {
    assert!(counts_of("a.ts", "class A { a() {} b() {} }", 2).is_empty());
}

#[test]
fn keyword_accessors_the_constructor_and_signatures_do_not_count() {
    let text = "class A { constructor() {} get x() { return 1; } set x(v) {} a(): void; a(n?: number): void {} abstract b(): void; }";
    assert!(counts_of("a.ts", text, 1).is_empty());
}

#[test]
fn a_trivial_getter_by_name_does_not_count_but_a_long_one_does() {
    let text = "class A { getA() { return 1; } isB() { return true; } setC(v) { this.c = v; } getD() { const x = 1; return x; } }";
    assert_eq!(counts_of("a.ts", text, 0), vec!["1/0"]);
}

#[test]
fn a_nested_class_and_an_object_literal_count_for_themselves() {
    let text = "class A { a() {} inner = class { b() {} c() {} }; o = { d() {}, e() {} }; }";
    assert_eq!(counts_of("a.ts", text, 1), vec!["2/1"]);
}

#[test]
fn a_property_holding_an_arrow_function_is_not_a_method() {
    assert!(counts_of("a.ts", "class A { f = () => { return 1; }; g = () => { return 2; }; }", 1).is_empty());
}

#[test]
fn javascript_methods_count_the_same_way() {
    let text = "class A { constructor() {} get x() { return 1; } a() {} b() {} static c() {} #d() {} }";
    assert_eq!(counts_of("a.js", text, 3), vec!["4/3"]);
}

fn flags(text: &str) -> Vec<(usize, usize)> {
    let trees = BTreeMap::from([("a.ts".to_owned(), parsed("a.ts", text).1)]);
    FlagParameterCheck::new("{value}".to_owned()).project(&trees).iter().filter_map(|found| found.span).map(|span| (span.start_line(), span.start_column())).collect()
}

const TESTED: &str = "export function f(a: string, on: boolean) { if (on) { return a; } return ''; }\n";

#[test]
fn a_tested_flag_that_a_call_passes_as_a_literal_is_reported() {
    assert_eq!(flags(&format!("{TESTED}f('x', true);")), vec![(1, 30)]);
}

#[test]
fn a_flag_that_no_call_in_the_file_passes_as_a_literal_is_left_alone() {
    assert!(flags(&format!("{TESTED}f('x', other);")).is_empty());
    assert!(flags(&format!("{TESTED}f(true, 'x');")).is_empty());
}

#[test]
fn a_function_that_is_not_exported_is_left_alone() {
    assert!(flags("function f(on: boolean) { if (on) { go(); } }\nf(true);").is_empty());
}

#[test]
fn a_flag_that_is_used_for_more_than_a_test_is_left_alone() {
    for body in ["return on;", "go(on);", "if (on && x) { go(); }", "if (on === true) { go(); }", "on = false; if (on) { go(); }", "while (on) { go(); }"] {
        let text = format!("export function f(on: boolean) {{ {body} }}\nf(true);");
        assert!(flags(&text).is_empty(), "{body}");
    }
}

#[test]
fn a_negated_flag_and_a_conditional_expression_are_tests() {
    for body in ["if (!on) { go(); }", "if (!!on) { go(); }", "return on ? 1 : 2;"] {
        let text = format!("export function f(on: boolean) {{ {body} }}\nf(true);");
        assert_eq!(flags(&text).len(), 1, "{body}");
    }
}

#[test]
fn a_flag_with_a_default_value_and_no_annotation_is_a_flag() {
    assert_eq!(flags("export function f(on = false) { if (on) { go(); } }\nf(true);").len(), 1);
}

#[test]
fn two_boolean_parameters_are_left_to_the_other_rule() {
    assert!(flags("export function f(a: boolean, b: boolean) { if (a) { go(b); } }\nf(true, false);").is_empty());
}

#[test]
fn a_private_method_is_left_alone_and_a_called_method_is_reported() {
    let text = "class A { private p(on: boolean) { if (on) { go(); } } q(on: boolean) { if (on) { go(); } } run() { this.p(true); this.q(false); } }";
    assert_eq!(flags(text), vec![(1, 58)]);
}

#[test]
fn overloads_setters_and_constructors_are_left_alone() {
    let text = "export class A { constructor(on: boolean) { if (on) { go(); } } set s(on: boolean) { if (on) { go(); } } m(on: boolean): void; m(on: boolean) { if (on) { go(); } } }\nnew A(true); a.s = true; a.m(true);";
    assert!(flags(text).is_empty());
}

fn commented(path: &str, text: &str) -> Vec<(usize, usize)> {
    places(&CommentedOutCodeCheck::new(parse_fragment, "m".to_owned()), path, text)
}

#[test]
fn a_run_of_code_is_reported_once_at_its_first_line() {
    assert_eq!(commented("a.ts", "x();\n  // const a = f(1);\n  // g(a);\ny();"), vec![(2, 3)]);
}

#[test]
fn two_runs_apart_are_two_findings() {
    assert_eq!(commented("a.ts", "// a = f(1);\nx();\n// b = g(2);"), vec![(1, 1), (3, 1)]);
}

#[test]
fn words_labels_and_urls_are_not_code() {
    for comment in ["// deprecated", "// Note: see below", "// TODO: x", "// https://example.com", "// Note (important)", "// return early"] {
        assert!(commented("a.ts", comment).is_empty(), "{comment}");
    }
}

#[test]
fn a_call_without_a_semicolon_is_code_unless_it_is_a_usage_note() {
    assert_eq!(commented("a.ts", "// console.log(a, 1)").len(), 1);
    assert_eq!(commented("a.ts", "// run(1)").len(), 1);
    for note in ["// app.get(path, handler)", "// run()", "// console.log(a)"] {
        assert!(commented("a.ts", note).is_empty(), "{note}");
    }
    assert_eq!(commented("a.ts", "// app.get(path, handler);").len(), 1);
    assert_eq!(commented("a.ts", "// app.get(path, handler)\n// app.post(path, handler)").len(), 1);
}

#[test]
fn a_literal_a_dot_a_comma_or_an_operator_alone_is_not_code() {
    for text in ["// 404", "// Object.assign", "// tar.gz, dir/file.txt", "// a / b", "// a & b", "// a < b", "// [1, 2]", "// experimental\n// todo"] {
        assert!(commented("a.ts", text).is_empty(), "{text}");
    }
}

#[test]
fn an_arrow_new_await_assignment_or_semicolon_is_code() {
    for text in ["// x = 1", "// x += 1", "// new Foo", "// await done", "// () => 1"] {
        assert_eq!(commented("a.ts", text).len(), 1, "{text}");
    }
}

#[test]
fn markup_in_a_tsx_comment_is_not_code() {
    assert!(commented("a.tsx", "// <h2 align=\"center\">Title</h2>").is_empty());
}

#[test]
fn directives_and_tagged_lines_hide_the_run() {
    for run in ["// eslint-disable-next-line\n// a = f(1);", "// @example\n// a = f(1);", "// ```\n// a = f(1);\n// ```", "/// <reference types=\"node\" />", "// #region x\n// a = f(1);"] {
        assert!(commented("a.ts", run).is_empty(), "{run}");
    }
}

#[test]
fn block_comments_and_trailing_comments_are_skipped() {
    assert!(commented("a.ts", "/* a = f(1); */\n/**\n * b = g(2);\n */\nx = 1; // c = h(3);").is_empty());
}

#[test]
fn text_inside_a_string_or_template_is_not_a_comment() {
    assert!(commented("a.ts", "const a = \"// b = f(1);\";\nconst c = `// d = g(2);`;").is_empty());
}

#[test]
fn a_blank_line_ends_a_run_so_each_part_is_judged_alone() {
    assert_eq!(commented("a.ts", "// a = f(1);\n\n// Note: b\n// c = g(2);"), vec![(1, 1), (3, 1)]);
    assert_eq!(commented("a.ts", "// a = f(1);\n// Note: b\n// c d"), vec![(1, 1)], "code next to a line of prose");
}

#[test]
fn javascript_runs_are_parsed_as_javascript() {
    assert_eq!(commented("a.js", "// if (a) {\n//   run(a);\n// }"), vec![(1, 1)]);
}

#[test]
fn a_fragment_that_does_not_parse_is_not_code() {
    assert!(commented("a.ts", "// }\n// a = ;").is_empty());
}

#[test]
fn a_name_or_a_literal_statement_is_never_code_whatever_its_semicolon() {
    for text in ["// lt;", "// filename;\n// fileType;", "// -3.40e38, 3.40e38;", "// (\"four items\");", "// a, b;"] {
        assert!(commented("a.ts", text).is_empty(), "{text}");
    }
    assert_eq!(commented("a.ts", "// lt;\n// run(1);").len(), 1);
}

#[test]
fn a_usage_note_may_spread_names_or_join_them_with_operators() {
    for text in ["// app.on(method, path, ...handlers)", "// Unsupported (error-throwing)", "// Note (see-below)"] {
        assert!(commented("a.ts", text).is_empty(), "{text}");
    }
    assert_eq!(commented("a.ts", "// app.on(method, ...handlers);").len(), 1);
}

#[test]
fn a_fragment_that_the_frontend_repaired_by_dropping_text_is_not_code() {
    assert!(commented("a.js", "// same as server.start(0, done)").is_empty());
    assert!(commented("a.ts", "// e.g. client().path.toString()").is_empty());
    assert_eq!(commented("a.js", "// server.start(0, done);").len(), 1);
}

#[test]
fn a_caught_local_that_is_returned_awaited_or_passed_on_is_still_observed() {
    for tail in ["return r;", "await r;", "use(r);", "return await r;"] {
        let text = format!("async function f() {{ const r = go(); q = r.catch(() => {{}}); {tail} }}");
        assert!(found("a.ts", &text).is_empty(), "{tail}");
    }
}

#[test]
fn a_caught_local_that_nothing_observes_is_reported() {
    for tail in ["return s;", "use(s);", ""] {
        let text = format!("function f() {{ const r = go(); q = r.catch(() => {{}}); {tail} }}");
        assert_eq!(found("a.ts", &text).len(), 1, "{tail}");
    }
}

#[test]
fn a_member_awaited_in_another_method_of_the_class_is_observed() {
    let kept = "class A { stop() { void this.p?.catch(() => {}); } async run() { await this.p; } }";
    assert!(found("a.ts", kept).is_empty());
    let lost = "class A { stop() { void this.p?.catch(() => {}); } run() { this.p = go(); } }";
    assert_eq!(found("a.ts", lost).len(), 1);
}

#[test]
fn a_member_assigned_from_an_observed_local_is_observed() {
    let kept = "class A { stop() { void this.p?.catch(() => {}); } async go() { const j = go(); this.p = j; await j; } }";
    assert!(found("a.ts", kept).is_empty());
    let lost = "class A { stop() { void this.p?.catch(() => {}); } go() { const j = go(); this.p = j; } }";
    assert_eq!(found("a.ts", lost).len(), 1);
    let chain = "class A { stop() { void this.p?.catch(() => {}); } go() { const j = go(); const k = j; this.p = k; await j; } }";
    assert_eq!(found("a.ts", chain).len(), 1);
}
