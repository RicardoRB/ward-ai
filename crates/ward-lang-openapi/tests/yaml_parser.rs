//! The YAML and JSON parser: the cases of the Java `Yaml*Test` classes and the OpenAPI fixtures.

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_lang_openapi::application::OpenApiLanguageFrontend;
use ward_lang_openapi::domain::yaml::{parse, syntax};

const LONG_LINE: usize = 200_000;
const BOMB_LEVELS: usize = 25;
const DEEP: usize = 5000;
const OFFSET_OF_TWELVE: usize = 8;

fn at(span: &Span) -> String {
    format!("{}:{}", span.start_line(), span.start_column())
}

fn end(span: &Span) -> String {
    format!("{}:{}", span.end_line(), span.end_column())
}

fn value(node: &SyntaxNode) -> String {
    node.fields.get(syntax::VALUE).cloned().unwrap_or_default()
}

fn entry(entry: &SyntaxNode) -> String {
    format!("{}={}", value(&entry.children[0]), render(&entry.children[1]))
}

fn render(node: &SyntaxNode) -> String {
    match node.kind.as_str() {
        syntax::OBJECT => {
            let parts: Vec<String> = node.children.iter().map(entry).collect();
            format!("{{{}}}", parts.join(","))
        }
        syntax::ARRAY => {
            let parts: Vec<String> = node.children.iter().map(render).collect();
            format!("[{}]", parts.join(","))
        }
        syntax::STRING => format!("\"{}\"", value(node)),
        syntax::NULL => "~".to_owned(),
        _ => value(node),
    }
}

/// The compact text of a tree, or `ERROR line:column message` for a text with a problem.
fn dump(text: &str) -> String {
    let result = parse(text);
    match result.diagnostics.first() {
        Some(problem) => format!("ERROR {}:{} {}", problem.line, problem.column, problem.message),
        None => render(&result.tree),
    }
}

fn tree(text: &str) -> SyntaxNode {
    parse(text).tree
}

#[test]
fn reads_block_mappings_and_sequences() {
    assert_eq!(
        dump("a: 1\nb:\n  c: x\n  d: [1, two]\ne:\n- p\n- q: r\n  s: t\n"),
        "{a=1,b={c=\"x\",d=[1,\"two\"]},e=[\"p\",{q=\"r\",s=\"t\"}]}"
    );
}

#[test]
fn resolves_scalar_types_by_the_core_schema() {
    assert_eq!(
        dump("a: true\nb: null\nc: ~\nd: 1.5e3\ne: yes\nf: 0x1F\ng: \"1\"\nh:\n"),
        "{a=true,b=~,c=~,d=1.5e3,e=\"yes\",f=0x1F,g=\"1\",h=~}"
    );
}

#[test]
fn number_forms_of_the_core_schema() {
    let numbers = ["1", "-1", "+1", "0o17", "0x1F", ".5", "1.", "1.5", "1e3", "1.5E-3", ".inf", "-.Inf", "+.INF", ".nan"];
    for number in numbers {
        let node = tree(&format!("a: {number}\n"));
        assert_eq!(node.children[0].children[1].kind, syntax::NUMBER, "{number}");
    }
    let texts = ["1e", ".", "0o8", "0x", "1.5.2", "+.nan", ".e3", "Null1", "yes", "1_000"];
    for text in texts {
        let node = tree(&format!("a: {text}\n"));
        assert_eq!(dump(&format!("a: {text}\n")), format!("{{a=\"{text}\"}}"), "{text}");
        assert_eq!(node.children[0].children[1].kind, syntax::STRING, "{text}");
    }
}

#[test]
fn numeric_keys_are_text() {
    let key = &tree("200: ok\n").children[0].children[0];
    assert_eq!(key.kind, syntax::KEY);
    assert_eq!(key.fields.get(syntax::VALUE).map(String::as_str), Some("200"));
    assert_eq!(key.fields.get(syntax::NUMERIC).map(String::as_str), Some("true"));
}

#[test]
fn reads_quoted_scalars_and_escapes() {
    assert_eq!(
        dump("a: 'it''s'\nb: \"tab\\there \\u00e9 \\\\\"\nc: \"x\n  y\"\n"),
        "{a=\"it's\",b=\"tab\there \u{e9} \\\",c=\"x y\"}"
    );
}

#[test]
fn reads_block_scalars() {
    assert_eq!(
        dump("a: |\n  one\n  two\nb: >\n  fold\n  ed\n\n  para\nc: |-\n  x\n\nd: 1\n"),
        "{a=\"one\ntwo\n\",b=\"fold ed\npara\n\",c=\"x\",d=1}"
    );
}

#[test]
fn keep_and_strip_chomping() {
    assert_eq!(dump("a: |+\n  x\n\nb: |-\n  y\n"), "{a=\"x\n\n\",b=\"y\"}");
}

#[test]
fn reads_multi_line_plain_scalars() {
    assert_eq!(
        dump("a: first\n  second\n\n  third\nb: 2\n"),
        "{a=\"first second\nthird\",b=2}"
    );
}

#[test]
fn ignores_comments_and_trailing_comments() {
    assert_eq!(
        dump("# top\na: 1 # one\n# mid\nb: 'x' # two\nc: [1, # in\n 2]\n"),
        "{a=1,b=\"x\",c=[1,2]}"
    );
}

#[test]
fn expands_anchors_aliases_and_merges() {
    assert_eq!(
        dump("base: &b\n  x: 1\n  y: 2\nuse:\n  <<: *b\n  y: 3\nref: *b\n"),
        "{base={x=1,y=2},use={x=1,y=3},ref={x=1,y=2}}"
    );
}

#[test]
fn a_merge_after_an_entry_keeps_the_entry_and_spans_the_mapping() {
    let text = "base: &b\n  x: 1\n  y: 2\nuse:\n  y: 3\n  <<: *b\n";
    assert_eq!(dump(text), "{base={x=1,y=2},use={y=3,x=1}}");
    let used = &tree(text).children[1].children[1];
    assert_eq!(at(&used.span), "2:3");
    assert_eq!(end(&used.span), "5:7");
}

#[test]
fn an_expanded_alias_keeps_its_site_and_its_original_position() {
    let root = tree("a: &x\n  k: 1\nb: *x\n");
    let alias = &root.children[1].children[1];
    assert_eq!(alias.fields.get(syntax::ALIAS).map(String::as_str), Some("x"));
    assert_eq!(alias.fields.get(syntax::ORIGIN).map(String::as_str), Some("2:3"));
    assert_eq!(at(&alias.span), "3:4");
    assert_eq!(at(&alias.children[0].children[1].span), "2:6");
}

#[test]
fn json_and_yaml_give_the_same_tree() {
    let json = "{\"a\": [1, \"two\", true, null], \"b\": {\"c\": 1.5}, \"d\": \"\"}";
    let yaml = "a:\n  - 1\n  - two\n  - true\n  - null\nb:\n  c: 1.5\nd: \"\"\n";
    assert_eq!(dump(json), dump(yaml));
    assert!(dump(json).starts_with("{a=[1,"));
}

#[test]
fn a_minified_json_document_has_columns_on_its_one_line() {
    let root = tree("{\"a\":1,\"bb\":[true]}");
    let second = &root.children[1].children[0].span;
    assert_eq!(at(second), "1:8");
    assert_eq!(end(second), "1:12");
}

#[test]
fn positions_are_lines_and_columns_of_keys_and_values() {
    let root = tree("a:\n  b: 12\n");
    let inner = &root.children[0].children[1];
    let number = &inner.children[0].children[1];
    assert_eq!(at(&number.span), "2:6");
    assert_eq!(end(&number.span), "2:8");
    assert_eq!(number.span.start_offset(), OFFSET_OF_TWELVE);
}

#[test]
fn crlf_line_endings_and_a_byte_order_mark_keep_positions() {
    let root = tree("\u{FEFF}a: 1\r\nb: 2\r\n");
    let first = &root.children[0].children[0].span;
    let second = &root.children[1].children[0].span;
    assert_eq!(at(first), "1:1");
    assert_eq!(first.start_offset(), 1);
    assert_eq!(at(second), "2:1");
}

#[test]
fn offsets_count_code_points() {
    let root = tree("a: \"\u{1F600}\"\nb: 1\n");
    let key = &root.children[1].children[0].span;
    assert_eq!(at(key), "2:1");
    assert_eq!(key.start_offset(), 7);
}

#[test]
fn a_very_long_line_is_read() {
    let long = "x".repeat(LONG_LINE);
    assert_eq!(dump(&format!("a: {long}\n")), format!("{{a=\"{long}\"}}"));
}

#[test]
fn a_null_value_has_a_zero_width_position() {
    let value = &tree("a:\nb: 1\n").children[0].children[1];
    assert_eq!(value.kind, syntax::NULL);
    assert_eq!(at(&value.span), "1:3");
}

#[test]
fn rejects_tab_indentation() {
    assert_eq!(dump("a:\n\tb: 1\n"), "ERROR 2:1 tab characters cannot indent a line");
}

#[test]
fn rejects_empty_and_comment_only_input() {
    assert_eq!(dump(""), "ERROR 1:1 the document is empty");
    assert_eq!(dump("# nothing\n\n"), "ERROR 1:1 the document is empty");
}

#[test]
fn rejects_binary_input() {
    assert_eq!(dump("ab\0cd"), "ERROR 1:3 the file is binary, not text");
}

#[test]
fn a_failed_text_has_an_empty_document() {
    let result = parse("a: [1");
    assert!(!result.valid());
    assert_eq!(result.tree.kind, syntax::DOCUMENT);
    assert!(result.tree.children.is_empty());
}

#[test]
fn rejects_an_unterminated_string() {
    assert!(dump("a: \"open\nb: 1\n").starts_with("ERROR 1:4 unterminated"));
    assert_eq!(dump("a: 'open"), "ERROR 1:4 unterminated single-quoted string");
}

#[test]
fn rejects_what_it_does_not_read() {
    assert_eq!(dump("a: !!str 1\n"), "ERROR 1:4 tags are not supported");
    assert_eq!(dump("? a\n: b\n"), "ERROR 1:1 complex mapping keys are not supported");
    assert_eq!(dump("%YAML 1.2\n---\na: 1\n"), "ERROR 1:1 YAML directives are not supported");
    assert_eq!(dump("a: *missing\n"), "ERROR 1:4 the alias 'missing' has no anchor before it");
}

#[test]
fn an_alias_bomb_is_rejected() {
    let levels: Vec<String> = (1..BOMB_LEVELS)
        .map(|level| format!("l{level}: &l{level} [*l{0}, *l{0}]", level - 1))
        .collect();
    let bomb = format!("l0: &l0 [x, x]\n{}", levels.join("\n"));
    assert!(dump(&bomb).contains("too many nodes"));
}

#[test]
fn deep_nesting_is_rejected_not_a_stack_overflow() {
    let text = format!("{}{}", "[".repeat(DEEP), "]".repeat(DEEP));
    assert!(dump(&text).contains("nested too deeply"));
}

#[test]
fn rejects_a_duplicate_key_naming_both_lines() {
    assert_eq!(
        dump("get: 1\nput: 2\nget: 3\n"),
        "ERROR 3:1 duplicate key 'get' (lines 1 and 3)"
    );
}

#[test]
fn rejects_a_duplicate_key_in_a_flow_mapping() {
    assert!(dump("{\"a\": 1, \"a\": 2}").starts_with("ERROR 1:10 duplicate key 'a'"));
}

#[test]
fn rejects_more_than_one_document() {
    assert_eq!(
        dump("a: 1\n---\nb: 2\n"),
        "ERROR 2:1 more than one document in a file is not supported"
    );
    assert_eq!(dump("---\na: 1\n...\n"), "{a=1}");
}

#[test]
fn rejects_bad_indentation_and_nested_mappings_on_the_key_line() {
    assert!(dump("a: 1\n  b: 2\n").starts_with("ERROR 2:3 "));
    assert_eq!(dump("a: b: c\n"), "ERROR 1:4 a mapping is not allowed here");
    assert!(dump("a: 1\n- b\n").starts_with("ERROR 2:1 "));
}

#[test]
fn a_syntax_error_on_a_later_line_names_that_line() {
    assert!(dump("a:\n  b: 1\n  c: 2\n d: 3\n").starts_with("ERROR 4:2 "));
}

#[test]
fn an_unreadable_flow_collection_is_a_diagnostic() {
    assert!(dump("[1, 2").starts_with("ERROR "));
    assert!(dump("{\"a\": 1,, }").starts_with("ERROR "));
}

#[test]
fn the_frontend_reports_a_diagnostic_as_a_finding() {
    let unit = SourceUnit::new("api.yaml", AnalysisLanguage::OpenApi, "a: [1").unwrap();
    let parsed = OpenApiLanguageFrontend.parse(&unit);
    assert_eq!(parsed.tree.kind, syntax::DOCUMENT);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("api.yaml"));
    assert_eq!((finding.line(), finding.column()), (Some(1), Some(6)));
    let valid = SourceUnit::new("api.yaml", AnalysisLanguage::OpenApi, "a: 1\n").unwrap();
    assert!(OpenApiLanguageFrontend.parse(&valid).diagnostics.is_empty());
}

fn fixtures() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-cli/src/test/resources/rules/openapi");
    let mut files = Vec::new();
    for rule in fs::read_dir(root).unwrap() {
        for file in fs::read_dir(rule.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let yaml = Path::new(&name).extension().is_some_and(|ext| ext == "yaml");
            if yaml && (name.starts_with("violating") || name.starts_with("passing")) {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

#[test]
fn every_open_api_fixture_parses_without_a_diagnostic() {
    let files = fixtures();
    assert!(files.len() > 100, "{} fixtures", files.len());
    for path in files {
        let text = fs::read_to_string(&path).unwrap();
        let result = parse(&text);
        assert!(result.valid(), "{}: {:?}", path.display(), result.diagnostics);
    }
}
