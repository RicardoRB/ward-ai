//! The Rust syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

// The syntax fixtures of the Java module, read in place: a `.rs` copy under `crates` would be
// analysed by the crates' own `ward` gate.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/frontend-antlr/syntax/rust")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.rs", AnalysisLanguage::Rust, text).unwrap()
}

fn tree(text: &str) -> String {
    let parsed = RustFrontend.parse(&unit(text));
    assert!(parsed.diagnostics.is_empty(), "{text}");
    let mut out = String::new();
    dump(&parsed.tree, 0, &mut out);
    out
}

#[test]
fn every_syntax_fixture_gives_the_java_tree() {
    let mut names: Vec<_> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 12);
    for name in names {
        let text = fs::read_to_string(fixtures().join(&name)).unwrap();
        let golden =
            fs::read_to_string(root().join("golden/rust").join(format!("{name}.tree"))).unwrap();
        assert_eq!(tree(&text), golden, "{name}");
    }
}

#[test]
fn a_token_carries_its_text() {
    let parsed = RustFrontend.parse(&unit("fn f() -> u8 { 1 }\n"));
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert_eq!(
        leaves,
        ["", "fn", "f", "(", ")", "->", "u8", "{", "1", "}", "<EOF>"]
    );
}

fn collect(node: &SyntaxNode, out: &mut Vec<String>) {
    if node.children.is_empty() {
        out.push(node.fields.get("text").cloned().unwrap_or_default());
    }
    for child in &node.children {
        collect(child, out);
    }
}

#[test]
fn the_arguments_of_a_std_macro_are_expressions() {
    let dumped = tree("fn f(n: u8) { println!(\"{n}\", n = n + 1); }\n");
    assert!(dumped.contains("macroNamedArgument"), "{dumped}");
    let other = tree("fn f() { my_macro!(a + 1); }\n");
    assert!(!other.contains("macroNamedArgument"), "{other}");
    assert!(other.contains("tokenTreeToken"), "{other}");
}

#[test]
fn a_comment_sits_before_the_node_after_it() {
    let dumped = tree("// lead\nfn f() {}\n");
    assert!(dumped.starts_with("crate 2:1-2:1\n  comment 1:1-1:7\n"), "{dumped}");
}

#[test]
fn a_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let parsed = RustFrontend.parse(&unit("fn f( {\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.rs"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn a_nul_byte_does_not_stop_the_parse() {
    let parsed = RustFrontend.parse(&unit("const S: &str = \"\0\";\n"));
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn a_generic_close_glued_to_an_equals_sign_is_a_syntax_error_as_in_the_java_lexer() {
    // `RustLexer.g4` reads `>=`, so `Vec<u8>=` has no parse; `a..=b` and `&&x` still parse.
    let glued = RustFrontend.parse(&unit("fn main(){let v:Vec<u8>=vec![];}\n"));
    assert_eq!(glued.diagnostics.len(), 1);
    assert_eq!(glued.diagnostics[0].line(), Some(1));
    assert_eq!(glued.diagnostics[0].column(), Some(23));
    let fine = RustFrontend.parse(&unit("fn f(a:&&u8,s:&[u8]){let _=&s[..=1];}\n"));
    assert!(fine.diagnostics.is_empty());
}

/// The node kinds of a dump, in order.
fn kinds(dumped: &str) -> Vec<&str> {
    dumped
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect()
}

/// Whether `wanted` are kinds of the dump in this order, other kinds between them allowed.
fn in_order(dumped: &str, wanted: &[&str]) -> bool {
    let mut left = wanted.iter();
    let mut next = left.next();
    for kind in kinds(dumped) {
        if next == Some(&kind) {
            next = left.next();
        }
    }
    next.is_none()
}

fn count(dumped: &str, kind: &str) -> usize {
    kinds(dumped).iter().filter(|k| **k == kind).count()
}

/// The place of the one syntax finding of `text`.
fn syntax_place(text: &str) -> (usize, usize) {
    let parsed = RustFrontend.parse(&unit(text));
    assert_eq!(parsed.diagnostics.len(), 1, "{text}");
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax", "{text}");
    (finding.line().unwrap(), finding.column().unwrap())
}

const LIFETIME_FIRST: [&str; 9] = [
    "traitObjectType",
    "'dyn'",
    "typeParamBounds",
    "typeParamBound",
    "lifetime",
    "'+'",
    "typeParamBound",
    "traitBound",
    "typePath",
];

#[test]
fn a_lifetime_first_in_a_dyn_bound_list_is_the_first_bound_after_the_dyn_keyword() {
    for text in [
        "fn f() { let f: Box<dyn 'static + FnOnce()> = Box::new(|| {}); }\n",
        "fn f() { let x: Box<dyn 'a + Trait>; }\n",
        "fn f() { let x: Box<dyn '_ + Fn()>; }\n",
        "fn f(x: &(dyn 'a + Trait)) {}\n",
        "fn f(x: &mut (dyn 'a + Trait)) {}\n",
    ] {
        let dumped = tree(text);
        assert!(in_order(&dumped, &LIFETIME_FIRST), "{text}\n{dumped}");
        assert_eq!(count(&dumped, "traitObjectType"), 1, "{text}");
    }
}

#[test]
fn a_dyn_bound_list_with_a_lifetime_first_keeps_every_later_bound() {
    let dumped = tree("fn f() { let x: Box<dyn 'a + Trait + Send>; }\n");
    assert_eq!(count(&dumped, "typeParamBound"), 3, "{dumped}");
    assert_eq!(count(&dumped, "lifetime"), 1, "{dumped}");
    assert_eq!(count(&dumped, "'+'"), 2, "{dumped}");
    assert!(dumped.contains("LIFETIME_OR_LABEL 1:25-1:26"), "{dumped}");
}

#[test]
fn the_dyn_lifetime_keeps_the_text_and_the_span_of_the_lifetime_token() {
    let parsed = RustFrontend.parse(&unit("type T = Box<dyn 'static + Send>;\n"));
    assert!(parsed.diagnostics.is_empty());
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert!(leaves.contains(&"'static".to_owned()), "{leaves:?}");
    assert!(leaves.contains(&"dyn".to_owned()), "{leaves:?}");
    assert!(!leaves.iter().any(|t| t.starts_with('L')), "{leaves:?}");
}

#[test]
fn an_impl_bound_list_that_starts_with_a_lifetime_is_the_same_shape_as_the_dyn_one() {
    for text in [
        "fn f() -> impl 'static + Fn() { || {} }\n",
        "fn f(x: impl 'a + Trait) {}\n",
    ] {
        let dumped = tree(text);
        let wanted = LIFETIME_FIRST.map(|k| if k == "'dyn'" { "'impl'" } else { k });
        let wanted = wanted.map(|k| if k == "traitObjectType" { "implTraitType" } else { k });
        assert!(in_order(&dumped, &wanted), "{text}\n{dumped}");
    }
}

#[test]
fn a_dyn_bound_list_with_the_lifetime_last_is_unchanged() {
    let dumped = tree("fn f() { let x: Box<dyn Trait + 'a>; }\n");
    assert!(in_order(&dumped, &["traitObjectType", "'dyn'", "traitBound", "'+'", "lifetime"]));
}

#[test]
fn a_dyn_with_one_lifetime_and_no_bound_after_it_is_a_syntax_error() {
    assert_eq!(syntax_place("fn f(x: Box<dyn 'a>) {}\n"), (1, 17));
}

#[test]
fn outer_attributes_on_struct_pattern_fields_stay_in_the_tree() {
    let dumped = tree(
        "fn f(s: S) { let Session { mut token, #[cfg(feature = \"a\")] cache, \
         #[cfg(not(feature = \"a\"))] store } = s; }\n",
    );
    assert_eq!(count(&dumped, "outerAttribute"), 2, "{dumped}");
    assert_eq!(count(&dumped, "structPatternField"), 3, "{dumped}");
    assert!(in_order(&dumped, &["structPatternField", "outerAttribute", "identifier"]), "{dumped}");
    let field = dumped.lines().position(|l| l.trim_start().starts_with("outerAttribute")).unwrap();
    let before = dumped.lines().nth(field - 1).unwrap();
    assert!(before.trim_start().starts_with("structPatternField"), "{dumped}");
}

#[test]
fn an_outer_attribute_on_a_struct_pattern_field_of_a_match_arm_stays_in_the_tree() {
    for text in [
        "fn f() { match s { S { #[cfg(a)] x, .. } => {} } }\n",
        "fn f() { match s { S { #[cfg(a)] x: 1, ref y, #[b] .. } => {} } }\n",
    ] {
        let dumped = tree(text);
        assert!(count(&dumped, "outerAttribute") >= 1, "{text}\n{dumped}");
        assert!(in_order(&dumped, &["matchArm", "structPattern", "structPatternField", "outerAttribute"]), "{dumped}");
    }
}

#[test]
fn a_struct_pattern_attribute_before_the_rest_marker_goes_to_the_rest_element() {
    let dumped = tree("fn f(s: S) { let S { a, #[cfg(a)] .. } = s; }\n");
    assert!(in_order(&dumped, &["structPatternEtCetera", "outerAttribute"]), "{dumped}");
}

#[test]
fn an_attribute_on_a_struct_pattern_field_with_a_name_a_ref_or_a_mut_is_kept() {
    let dumped = tree(
        "fn f(s: S) { let S { #[a] x: 1, #[b] ref y, #[c] mut z } = s; }\n",
    );
    assert_eq!(count(&dumped, "outerAttribute"), 3, "{dumped}");
    assert_eq!(count(&dumped, "structPatternField"), 3, "{dumped}");
}

#[test]
fn an_outer_attribute_on_an_expression_stays_in_the_tree_before_its_leftmost_operand() {
    let dumped = tree("fn f() { let v = #[allow(unused)] 1 + 2; }\n");
    assert_eq!(count(&dumped, "outerAttribute"), 1, "{dumped}");
    assert!(in_order(&dumped, &["letStatement", "expression", "expression", "outerAttribute", "expression", "'+'"]), "{dumped}");
}

#[test]
fn an_outer_attribute_on_a_returned_or_assigned_expression_stays_in_the_tree() {
    for text in [
        "fn f() { return #[allow(unused)] 1 + 2; }\n",
        "fn f() { x = #[allow(unused)] g(); }\n",
        "fn f() { let v = #[a] #[b] 1; }\n",
    ] {
        let dumped = tree(text);
        assert!(count(&dumped, "outerAttribute") >= 1, "{text}\n{dumped}");
    }
    assert_eq!(count(&tree("fn f() { let v = #[a] #[b] 1; }\n"), "outerAttribute"), 2);
}

#[test]
fn attributes_written_with_no_space_before_their_operand_stay_in_the_tree() {
    let adjacent = tree("fn f() { let v = #[a]#[b]1; }\n");
    assert_eq!(count(&adjacent, "outerAttribute"), 2, "{adjacent}");
    let assigned = tree("fn f() { x = #[a]g(); y = #[b]\n#[c]h(); }\n");
    assert_eq!(count(&assigned, "outerAttribute"), 3, "{assigned}");
    let field = tree("fn f(s: S) { let S {#[a]x: 1 } = s; }\n");
    assert_eq!(count(&field, "outerAttribute"), 1, "{field}");
}

#[test]
fn an_attribute_that_tree_sitter_accepts_on_an_expression_still_works() {
    for text in [
        "fn f() { let a = [#[a] 1, 2]; }\n",
        "fn f() { g(#[a] 1, 2); }\n",
        "fn f() { let t = (#[a] 1, 2); }\n",
        "fn f() { #[a] g(); }\n",
        "fn f() { match x { #[a] 1 => {} _ => {} } }\n",
    ] {
        let dumped = tree(text);
        assert_eq!(count(&dumped, "outerAttribute"), 1, "{text}\n{dumped}");
    }
}

#[test]
fn outer_attributes_on_closure_parameters_stay_in_the_tree() {
    let dumped = tree("fn f() { let c = |#[allow(unused)] #[b] x: u8, y| x; }\n");
    assert_eq!(count(&dumped, "outerAttribute"), 2, "{dumped}");
    assert_eq!(count(&dumped, "closureParam"), 2, "{dumped}");
    assert!(in_order(&dumped, &["closureParam", "outerAttribute", "outerAttribute", "patternNoTopAlt", "':'"]), "{dumped}");
}

#[test]
fn attributes_rewritten_for_tree_sitter_do_not_remove_the_item_attributes() {
    let dumped = tree(
        "#[derive(Debug)]\nstruct S;\n#[cfg(test)]\nmod t {\n    #[test]\n    fn f() { let v = #[allow(unused)] 1; }\n}\n",
    );
    assert_eq!(count(&dumped, "outerAttribute"), 4, "{dumped}");
}

#[test]
fn an_attribute_and_a_lifetime_first_dyn_in_one_file_both_parse() {
    let dumped = tree(
        "fn f(s: S) { let S { #[a] x } = s; let b: Box<dyn 'a + T> = g(); let v = #[b] 1; }\n",
    );
    assert_eq!(count(&dumped, "outerAttribute"), 2, "{dumped}");
    assert_eq!(count(&dumped, "traitObjectType"), 1, "{dumped}");
}

#[test]
fn the_comments_around_an_attribute_that_was_rewritten_are_kept() {
    let dumped = tree("fn f() { let v = /* a */ #[x] /* b */ 1; }\n");
    assert_eq!(count(&dumped, "comment"), 2, "{dumped}");
    assert_eq!(count(&dumped, "outerAttribute"), 1, "{dumped}");
}

#[test]
fn an_attribute_on_a_tuple_struct_pattern_item_is_a_syntax_error_at_the_attribute() {
    // `tupleStructItems` of `RustParser.g4` is a list of patterns with no attributes.
    assert_eq!(syntax_place("fn f() { let S(#[cfg(a)] x, y) = s; }\n"), (1, 16));
}

#[test]
fn a_syntax_error_inside_a_pattern_is_at_the_token_that_is_not_accepted() {
    assert_eq!(syntax_place("fn f(s: S) { let S { mut a, $ b } = s; }\n"), (1, 29));
}

#[test]
fn a_syntax_error_in_a_let_value_is_at_the_token_that_is_not_accepted() {
    assert_eq!(syntax_place("fn f() { let v = $ 1; }\n"), (1, 18));
}

#[test]
fn the_place_of_a_bad_token_is_the_same_with_an_attribute_before_it() {
    assert_eq!(syntax_place("fn f(s: S) { let S { mut a, #[x] b, $ c } = s; }\n"), (1, 37));
    assert_eq!(syntax_place("fn f() { let v = #[x] $ 1; }\n"), (1, 23));
}

#[test]
fn a_syntax_error_after_a_valid_statement_start_is_at_the_next_token() {
    assert_eq!(syntax_place("fn f() {\n    let v = ? 1;\n}\n"), (2, 13));
    assert_eq!(syntax_place("fn f() {\n    x = ? 3;\n}\n"), (2, 9));
}

#[test]
fn a_missing_token_is_reported_where_tree_sitter_inserts_it() {
    assert_eq!(syntax_place("fn f( {\n}\n"), (1, 6));
    assert_eq!(syntax_place("fn f() { let a = 1 let b = 2; }\n"), (1, 19));
}

#[test]
fn an_unclosed_block_is_reported_at_the_end_of_the_file() {
    assert_eq!(syntax_place("fn f() {"), (1, 9));
    assert_eq!(syntax_place("fn f() {\n    let x = 1;\n"), (3, 1));
}

#[test]
fn a_skipped_keyword_in_a_block_is_reported_at_the_keyword() {
    assert_eq!(syntax_place("fn f() { if x { 1 } else }\n"), (1, 21));
}

#[test]
fn a_token_that_follows_the_accepted_start_of_a_statement_with_no_space_is_the_place_of_the_error() {
    assert_eq!(syntax_place("fn f() { foo(1)let y = 2; }\n"), (1, 16));
    assert_eq!(syntax_place("fn f() { foo(1)fn h() {} }\n"), (1, 16));
}

fn corpus_sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            corpus_sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

// The trees of the pinned Rust corpora under `target/rust-corpus/`, written to `target/rust-corpus-trees/` with the
// names a Java `SpikeTreeDumpTest` run over the same folders writes, for `diff -r`. Skipped when the folder is absent.
#[test]
fn writes_the_trees_of_the_pinned_corpora() {
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let corpus = target.join("rust-corpus");
    if !corpus.is_dir() {
        return;
    }
    for folder in ["ripgrep-15.2.0", "tokio-tokio-1.54.1"] {
        let root = corpus.join(folder);
        let mut files = Vec::new();
        corpus_sources(&root, &mut files);
        for file in files {
            let parsed = RustFrontend.parse(&unit(&fs::read_to_string(&file).unwrap()));
            let mut out = String::new();
            dump(&parsed.tree, 0, &mut out);
            let name = format!("{folder}/{}.tree", file.strip_prefix(&root).unwrap().display());
            let path = target.join("rust-corpus-trees").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, out).unwrap();
        }
    }
}

/// The kinds that follow the first `anchor` kind of the dump, `len` of them.
fn after(dumped: &str, anchor: &str, len: usize) -> Vec<String> {
    let all = kinds(dumped);
    let at = all.iter().position(|k| *k == anchor).unwrap();
    all[at..].iter().take(len).map(|k| (*k).to_string()).collect()
}

#[test]
fn a_prefix_operator_after_a_valueless_jump_starts_the_value_of_the_jump() {
    for jump in ["break", "return"] {
        for op in ["-", "*", "&"] {
            let dumped = tree(&format!("fn f() {{ {jump} {op}x; }}\n"));
            let want = [format!("'{jump}'"), "expression".into(), format!("'{op}'"), "expression".into()];
            assert_eq!(after(&dumped, &want[0], want.len()), want, "{jump} {op}");
        }
    }
}

#[test]
fn a_binary_chain_after_a_valueless_jump_is_the_value_of_the_jump() {
    let cases: [(&str, &str, &[&str]); 4] = [
        ("break -1 + 2", "'break'", &["'break'", "expression", "expression", "'-'"]),
        ("break 'a -1 + 2", "'break'", &["'break'", "LIFETIME_OR_LABEL", "expression", "expression", "'-'"]),
        ("return *x * 2 - 3", "'return'", &["'return'", "expression", "expression", "expression", "'*'"]),
        ("return &x & y", "'return'", &["'return'", "expression", "expression", "'&'"]),
    ];
    for (text, anchor, want) in cases {
        let dumped = tree(&format!("fn f() {{ {text}; }}\n"));
        assert_eq!(after(&dumped, anchor, want.len()), want, "{text}");
    }
}

#[test]
fn a_binary_operator_after_a_jump_that_has_a_value_stays_a_binary_expression() {
    let dumped = tree("fn f() { a - 1; }\n");
    assert_eq!(after(&dumped, "expression", 3)[..2], ["expression", "expression"]);
    let valued = tree("fn f() { break 5 - 1; }\n");
    assert_eq!(after(&valued, "'break'", 3), ["'break'", "expression", "expression"]);
    assert!(in_order(&valued, &["'break'", "literalExpression", "'-'", "literalExpression"]));
}

#[test]
fn a_dollar_crate_path_is_one_token_and_a_longer_name_is_not() {
    let whole = tree("macro_rules! m { () => { $crate::run() }; }\n");
    assert!(whole.contains("$crate"), "{whole}");
    let longer = tree("macro_rules! m { () => { $crater::run() }; }\n");
    assert!(!longer.contains("'$crate'"), "{longer}");
    assert_ne!(whole, longer);
}

#[test]
fn a_lone_quote_is_a_syntax_error_and_does_not_hang_the_lexer() {
    let parsed = RustFrontend.parse(&unit("fn f() { ' }\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].rule_id(), "syntax");
}

#[test]
fn a_struct_pattern_names_tuple_struct_fields_by_their_index() {
    for text in [
        "fn f(p: Pair) { let Pair { 0: first, 1: second, .. } = p; }\n",
        "fn f(p: Pair) { match p { Pair { 0: 1, 1: ref b } => {} } }\n",
        "fn f(Pair { 0: a, 1: mut b }: Pair) { let q = Pair { 0: a, 1: b }; }\n",
        "fn f(p: Pair) { let Pair { #[cfg(a)] 0: a, .. } = p; }\n",
    ] {
        let dumped = tree(text);
        assert!(in_order(&dumped, &["structPatternField", "tupleIndex"]), "{text}\n{dumped}");
    }
}

#[test]
fn attributes_around_inline_const_blocks_and_match_guards_stay_in_the_tree() {
    for text in [
        "fn f() { #[allow(unused)] const { () }; }\n",
        "fn f() { #[cfg(a)]\n const { let y = 1; } g(); }\n",
        "fn f() { g(#[allow(unused)] const { 1 }, [#[a] const { 2 }]); }\n",
        "fn f() { let x = const { #![allow(unused)] 3 }; }\n",
        "fn f() { match o { Some(x) if g(#[a] x) => {} _ => {} } }\n",
        "fn f() { match o { Some(x) if #[a] { x > 1 } => {} _ => {} } }\n",
    ] {
        let dumped = tree(text);
        assert!(dumped.contains("Attribute"), "{text}\n{dumped}");
    }
}

#[test]
fn an_attribute_where_the_language_takes_no_attribute_is_a_syntax_error() {
    for text in [
        "fn f(p: P) { let P(#[cfg(a)] a, b) = p; }\n",
        "fn f(p: P) { let (#[cfg(a)] a, b) = p; }\n",
        "fn f(p: [u8; 2]) { let [#[cfg(a)] a, b] = p; }\n",
        "fn f() { match o { Some(x) #[cfg(a)] if x => {} _ => {} } }\n",
    ] {
        syntax_place(text);
    }
}

/// The values that start with a token which also continues an expression.
const JUMP_VALUES: [&str; 28] = [
    "(x).min(y)", "(a) + b", "(a).b", "(a)?", "(a)[0]", "(a) as u8", "(a)..b", "(a, b).0", "(x).y().await",
    "(x).y::<T>()", "(n)", "(a, b)", "(a) || b", "(a) && b", "[a].len()", "[a, b]", "[a; 2]", "&mut x", "&&x",
    "&&mut x", "*x == y", "-1..3", "- 1 + 2", "|x| x", "|| x", "<T>::new()", "..b", "..=b",
];

/// The dump of `body` without the lines of the jump keyword and of its label.
fn jumped(body: &str) -> String {
    tree(&format!("fn f() {{{body}; }}\n"))
        .lines()
        .filter(|line| !["'break'", "'return'", "LIFETIME_OR_LABEL"].iter().any(|k| line.trim_start().starts_with(k)))
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn a_break_takes_the_value_that_a_return_takes() {
    for value in JUMP_VALUES {
        let returned = jumped(&format!(" return {value}"));
        assert_eq!(jumped(&format!(" break  {value}")), returned, "{value}");
        let labelled = jumped(&format!(" return    {value}"));
        assert_eq!(jumped(&format!(" break 'l  {value}")), labelled, "{value}");
    }
}

#[test]
fn the_value_of_a_jump_is_one_expression_after_the_keyword() {
    for jump in ["break", "return"] {
        for (value, first) in [("(x).min(y)", "expression"), ("|| x", "closureExpression"), ("&&x", "'&&'"), ("..=b", "'..='")] {
            let dumped = tree(&format!("fn f() {{ {jump} {value}; }}\n"));
            let want = [format!("'{jump}'"), "expression".into()];
            assert_eq!(after(&dumped, &want[0], want.len()), want, "{jump} {value}");
            assert!(in_order(&dumped, &[want[0].as_str(), "expression", first]), "{jump} {value}\n{dumped}");
        }
    }
}

#[test]
fn a_break_with_no_space_before_its_value_is_read_as_a_return_is() {
    let shape = |text: String| -> Vec<String> {
        let dumped = jumped(&text);
        kinds(&dumped).into_iter().map(str::to_owned).collect()
    };
    for value in ["(x).y()", "(a) + b", "[a].len()", "-1"] {
        assert_eq!(shape(format!("break({value})")), shape(format!("return({value})")), "{value}");
        assert_eq!(shape(format!("break{value}")), shape(format!("return{value}")), "{value}");
    }
}

#[test]
fn a_jump_keeps_its_keyword_and_label_as_tokens() {
    let parsed = RustFrontend.parse(&unit("fn f() { 'l: loop { break 'l (x).y(); } }\n"));
    assert!(parsed.diagnostics.is_empty());
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    let at = leaves.iter().position(|t| t == "break").unwrap();
    assert_eq!(leaves[at..at + 4], ["break", "'l", "(", "x"], "{leaves:?}");
    assert!(!leaves.iter().any(|t| t == "yield"), "{leaves:?}");
}

#[test]
fn a_macro_named_as_a_primitive_type_is_a_macro_call() {
    for call in [
        "str![[\"a\"]]", "str![[r#\"a\"#]]", "str![\"a\"]", "str!(\"a\")", "str! {\"a\"}", "str![]", "char![..]", "u8!(1)",
        "f(str![], 1)", "assert_eq!(o, str![[\"a\"]])", "vec![i32!(0), bool!()]",
    ] {
        let primitive = format!("fn f() {{ let v = {call}; {call}; }}\n");
        let other = primitive
            .replace("str!", "Str!")
            .replace("char!", "Char!")
            .replace("u8!", "U8!")
            .replace("i32!", "I32!")
            .replace("bool!", "Bool!");
        assert_eq!(tree(&primitive), tree(&other), "{call}");
        let mut leaves = Vec::new();
        collect(&RustFrontend.parse(&unit(&primitive)).tree, &mut leaves);
        assert!(!leaves.iter().any(|t| ["Str", "Char", "U8", "I32", "Bool"].contains(&t.as_str())), "{leaves:?}");
    }
}

#[test]
fn a_type_of_an_extern_block_takes_the_visibility_that_a_static_takes() {
    for visibility in ["pub", "pub(crate)", "pub(self)", "pub(super)", "pub(in a::b)", "pub(in crate)"] {
        let typed = tree(&format!("extern \"C\" {{ {visibility} type    O; }}\n"));
        let stated = tree(&format!("extern \"C\" {{ {visibility} static O: u8; }}\n"));
        let part = |dumped: &str| -> Vec<String> {
            let from = dumped.lines().position(|l| l.trim_start().starts_with("visibility")).unwrap();
            let lines = dumped.lines().skip(from);
            lines.take_while(|l| !l.trim_start().starts_with("typeAlias") && !l.trim_start().starts_with("staticItem")).map(str::to_owned).collect()
        };
        assert_eq!(part(&typed), part(&stated), "{visibility}");
        assert!(in_order(&typed, &["externalItem", "visibility", "'pub'", "typeAlias", "'type'"]), "{typed}");
    }
}

#[test]
fn extern_types_parse_among_attributes_comments_and_other_items() {
    let dumped = tree(
        "unsafe extern \"C\" {\n /// d\n #[a] pub /* c */ type A;\n type B;\n pub(crate)\n type C;\n pub fn f();\n}\n",
    );
    assert_eq!(count(&dumped, "externalItem"), 4, "{dumped}");
    assert_eq!(count(&dumped, "visibility"), 3, "{dumped}");
}

#[test]
fn a_type_with_a_visibility_and_no_value_outside_an_extern_block_is_a_syntax_error() {
    for text in [
        "pub type A;\n",
        "mod m { pub type A; }\n",
        "extern \"C\" { fn f(); }\npub type A;\n",
        "extern \"C\" fn f() { pub type A; }\n",
    ] {
        syntax_place(text);
    }
}

#[test]
fn a_broken_macro_call_and_a_broken_extern_type_stay_syntax_errors() {
    for text in ["fn f() { str![\"a\"; }\n", "extern \"C\" { pub type ; }\n"] {
        syntax_place(text);
    }
}

#[test]
fn a_broken_jump_stays_a_syntax_error() {
    for text in [
        "fn f() { break (x; }\n",
        "fn f() { break 'l (x) y; }\n",
        "fn f() { break [a, b; }\n",
        "fn f() { break ..=; }\n",
    ] {
        syntax_place(text);
    }
}
