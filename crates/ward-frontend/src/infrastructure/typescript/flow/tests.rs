//! Unit tests of the Flow lexer and stripper, with the cases of the Java `FlowStrippingTest`.

use super::kind::Kind;
use super::tokens::read;
use super::{marked, strip_always};

fn kinds(text: &str) -> Vec<Kind> {
    read(text).iter().map(|t| t.kind).collect()
}

fn texts(text: &str) -> Vec<String> {
    read(text).into_iter().map(|t| t.text).collect()
}

#[test]
fn keywords_win_over_identifiers_of_the_same_length_only() {
    assert_eq!(
        kinds("class classy as yield* null"),
        [
            Kind::Class,
            Kind::Identifier,
            Kind::As,
            Kind::YieldStar,
            Kind::NullLiteral
        ]
    );
}

#[test]
fn strict_words_follow_the_use_strict_directive() {
    assert_eq!(
        kinds("let interface"),
        [Kind::NonStrictLet, Kind::Identifier]
    );
    assert_eq!(
        kinds("'use strict'; let interface"),
        [
            Kind::StringLiteral,
            Kind::SemiColon,
            Kind::StrictLet,
            Kind::Interface
        ]
    );
}

#[test]
fn a_slash_divides_after_an_operand_and_starts_a_regex_elsewhere() {
    assert_eq!(
        kinds("a / b / c"),
        [
            Kind::Identifier,
            Kind::Divide,
            Kind::Identifier,
            Kind::Divide,
            Kind::Identifier
        ]
    );
    assert_eq!(
        kinds("x = /[/]a/gi;"),
        [
            Kind::Identifier,
            Kind::Assign,
            Kind::RegularExpressionLiteral,
            Kind::SemiColon
        ]
    );
}

#[test]
fn numbers_take_the_longest_literal() {
    assert_eq!(
        kinds("0x1F 10n 1.5e3 .5 010 0b1"),
        [
            Kind::HexIntegerLiteral,
            Kind::BigDecimalIntegerLiteral,
            Kind::DecimalLiteral,
            Kind::DecimalLiteral,
            Kind::OctalIntegerLiteral,
            Kind::BinaryIntegerLiteral
        ]
    );
}

#[test]
fn template_text_is_left_out_and_substitutions_nest() {
    assert_eq!(
        texts("`a${ {b: `c${d}`} }e`"),
        [
            "`", "${", "{", "b", ":", "`", "${", "d", "}", "`", "}", "}", "`"
        ]
    );
    let tokens = read("`${x}`");
    assert_eq!(tokens[1].kind, Kind::TemplateStringStartExpression);
    assert_eq!(tokens[3].kind, Kind::TemplateCloseBrace);
}

#[test]
fn comments_and_whitespace_are_hidden_and_offsets_count_utf16_units() {
    let tokens = read("/* é😀 */ a // x\n  b");
    assert_eq!(tokens.len(), 2);
    assert_eq!(
        (tokens[0].start, tokens[0].stop, tokens[0].line),
        (10, 11, 1)
    );
    assert_eq!((tokens[1].start, tokens[1].line), (19, 2));
}

#[test]
fn a_run_of_greater_signs_is_split() {
    assert_eq!(
        kinds("a >>= b"),
        [
            Kind::Identifier,
            Kind::MoreThan,
            Kind::MoreThan,
            Kind::Assign,
            Kind::Identifier
        ]
    );
}

#[test]
fn jsx_text_is_left_out_and_attributes_are_jsx_tokens() {
    assert_eq!(
        kinds("<a href=\"x\">hi {b}</a>"),
        [
            Kind::JsxOpenLt,
            Kind::JsxIdentifier,
            Kind::JsxIdentifier,
            Kind::Assign,
            Kind::JsxStringLiteral,
            Kind::JsxTagEnd,
            Kind::OpenBrace,
            Kind::Identifier,
            Kind::CloseBrace,
            Kind::JsxClosingTagStart,
            Kind::JsxIdentifier,
            Kind::JsxClosingTagEnd
        ]
    );
}

#[test]
fn flow_type_parameters_are_not_jsx() {
    assert_eq!(kinds("<T>(x) => x")[0], Kind::LessThan);
    assert_eq!(kinds("<T: Object>(x) => x")[0], Kind::LessThan);
    assert_eq!(kinds("<p>(loading)</p>")[0], Kind::JsxOpenLt);
    assert_eq!(kinds("a < b")[1], Kind::LessThan);
}

#[test]
fn the_pragma_must_stand_in_a_header_comment() {
    assert!(marked("#!/usr/bin/env node\n/**\n * @flow strict\n */\nx;"));
    assert!(marked("// @flow"));
    assert!(!marked("// @flowtype\nx;"));
    assert!(!marked("x; // @flow"));
}

#[test]
fn values_keep_their_position_after_stripped_annotations() {
    let text = "// @flow\nconst answer: ?number = compute(1);\n";
    let stripped = strip_always(text);
    assert_eq!(stripped.find("compute"), text.find("compute"));
    assert!(!stripped.contains("number"));
    assert_eq!(stripped.len(), text.len());
}

#[test]
fn match_as_an_ordinary_name_is_left_alone() {
    let plain = "const match = 1;\nconst found = match(input);\nitems.match(/b/);\nfoo(match);\n\
                 function match2(match) { return match(1) }\n\
                 class A { match(x) { return x; } }\n";
    assert_eq!(strip_always(plain), plain);
}

#[test]
fn a_match_statement_becomes_an_if_over_labelled_blocks() {
    assert_eq!(
        strip_always("match (x) {\n  'a' => { f(); }\n  _ => {}\n}\n"),
        "if    (x) {\n  _   :  { f(); }\n  _ :  {}\n}\n"
    );
}

#[test]
fn a_match_expression_becomes_an_array_of_the_scrutinee_and_the_values() {
    assert_eq!(
        strip_always("const v = match (x) { 1 => a(), _ => 0 };\n"),
        "const v = [     (x) ,      a(),      0 ];\n"
    );
}

#[test]
fn an_enum_keeps_its_name_as_a_variable() {
    assert_eq!(
        strip_always("enum E of string { A = 'a' }\n"),
        "var  E          ={         }\n"
    );
}

#[test]
fn an_as_cast_keeps_its_operand_in_parentheses_like_a_typecast() {
    assert_eq!(strip_always("x = x as T;\n"), "x =(x)    ;\n");
    assert_eq!(strip_always("o.a = o.a as T;\n"), "o.a =(o.a)    ;\n");
    assert_eq!(strip_always("f(x as T);\n"), "f(x     );\n");
}

#[test]
fn type_statements_imports_and_annotations_are_blanked() {
    assert_eq!(
        strip_always("type A = {a: number};\nimport type {B} from 'b';\nfunction f(x: A): B {}\n"),
        "                     \n                         \nfunction f(x   )    {}\n"
    );
}

#[test]
fn a_component_becomes_a_function_and_loses_its_renders_clause() {
    assert_eq!(
        strip_always("export component Foo(a as b: T) renders Bar {}\n"),
        "export function  Foo(     b   )             {}\n"
    );
}

#[test]
fn a_multibyte_annotation_becomes_one_space_per_utf16_unit() {
    assert_eq!(strip_always("let x: é = 1;"), "let x    = 1;");
    // The astral character is two UTF-16 units, so it leaves two spaces.
    assert_eq!(strip_always("let x: A<😀> = 1;"), "let x        = 1;");
}

/// With `WARD_FLOW_DUMP` set, compares with the Java dump in `target/ts-flow-dump` (`<name>.strip` and `<name>.toks` beside
/// the sources listed in `<dir>/list.txt`); a development aid, skipped when unset.
#[test]
fn the_java_dumps_match() {
    if std::env::var_os("WARD_FLOW_DUMP").is_none() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ts-flow-dump");
    let list = std::fs::read_to_string(dir.join("list.txt")).unwrap();
    let mut failures = Vec::new();
    for line in list.lines() {
        let (name, source) = line.split_once(' ').unwrap();
        let text = std::fs::read_to_string(source).unwrap();
        let expected = std::fs::read_to_string(dir.join(format!("{name}.strip"))).unwrap();
        let toks = std::fs::read_to_string(dir.join(format!("{name}.toks"))).unwrap();
        let actual_toks: String = read(&text)
            .iter()
            .map(|t| {
                format!(
                    "{:?} {} {} {} {}\n",
                    t.kind,
                    t.start,
                    t.stop,
                    t.line,
                    t.text
                        .replace('\\', "\\\\")
                        .replace('\n', "\\n")
                        .replace('\r', "\\r")
                )
            })
            .collect();
        let normalized = toks
            .replace("Function_ ", "Function ")
            .replace("Equals_ ", "Equals ")
            .replace("ARROW ", "Arrow ");
        if normalized != actual_toks {
            let at = normalized
                .lines()
                .zip(actual_toks.lines())
                .position(|(a, b)| a != b);
            failures.push(format!("{name}: tokens differ at {at:?}"));
        }
        if strip_always(&text) != expected {
            failures.push(format!("{name}: stripped text differs"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn strict_words_are_found_after_a_leading_directive_only() {
    let text = "'use strict'; let b; class C { static d = 1 }";
    let mut found: Vec<usize> = super::strict_words(text).into_iter().collect();
    found.sort_unstable();
    assert_eq!(found, [14, 31]);
    assert!(super::strict_words("let a; 'use strict'; let b;").is_empty());
    assert!(super::strict_words("class C { static d = 1 }").is_empty());
}
