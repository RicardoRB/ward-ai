use super::*;

/// What `literal_end` or `comment_end` skips from the start of `text`.
fn skipped(text: &str, literals: Literals) -> &str {
    let bytes = text.as_bytes();
    let end = comment_end(bytes, 0, literals).or_else(|| literal_end(bytes, 0, literals));
    &text[..end.unwrap_or(0)]
}

#[test]
fn a_string_ends_at_its_quote_and_not_at_an_escaped_one() {
    assert_eq!(skipped("\"a\\\"{\" + 1", Literals::Java), "\"a\\\"{\"");
    assert_eq!(skipped("'}' + 1", Literals::Python), "'}'");
}

#[test]
fn a_quote_that_its_line_does_not_close_is_an_ordinary_character() {
    assert_eq!(skipped("'t stop {\n'", Literals::Ecma), "");
}

#[test]
fn interpolations_are_skipped_with_the_literals_inside_them() {
    assert_eq!(skipped("`a ${ f({x: `}`}) } b` ;", Literals::Ecma), "`a ${ f({x: `}`}) } b`");
    assert_eq!(skipped("\"a ${ \"}\" } b\" ;", Literals::Kotlin), "\"a ${ \"}\" } b\"");
    assert_eq!(skipped("\"a \\( f(\")\") ) b\" ;", Literals::Swift), "\"a \\( f(\")\") ) b\"");
    assert_eq!(skipped("$\"{{ {f(\"}\")} b\" ;", Literals::CSharp), "$\"{{ {f(\"}\")} b\"");
}

#[test]
fn raw_and_multi_line_strings_end_at_their_own_closing_quotes() {
    assert_eq!(skipped("r#\"a \" }\"# ;", Literals::Rust), "r#\"a \" }\"#");
    assert_eq!(skipped("br\"}\" ;", Literals::Rust), "br\"}\"");
    assert_eq!(skipped("#\"a \" }\"# ;", Literals::Swift), "#\"a \" }\"#");
    assert_eq!(skipped("@\"a \"\" \\\" ;", Literals::CSharp), "@\"a \"\" \\\"");
    assert_eq!(skipped("@\"\"\"}\"\"\" ;", Literals::CSharp), "@\"\"\"}\"\"\"");
    assert_eq!(skipped("\"\"\"\"a \"\"\" }\"\"\"\" ;", Literals::CSharp), "\"\"\"\"a \"\"\" }\"\"\"\"");
    assert_eq!(skipped("'''a\n}''' ;", Literals::Python), "'''a\n}'''");
}

#[test]
fn a_rust_lifetime_is_not_a_character_literal() {
    assert_eq!(skipped("'a, 'b>", Literals::Rust), "");
    assert_eq!(skipped("'{' ;", Literals::Rust), "'{'");
    assert_eq!(skipped("'\\'' ;", Literals::Rust), "'\\''");
    assert_eq!(skipped("'é' ;", Literals::Rust), "'é'");
}

#[test]
fn block_comments_nest_only_where_the_language_nests_them() {
    assert_eq!(skipped("/* /* */ } */", Literals::Rust), "/* /* */ } */");
    assert_eq!(skipped("/* /* */ } */", Literals::Java), "/* /* */");
    assert_eq!(skipped("# }\n}", Literals::Python), "# }");
}

#[test]
fn a_regular_expression_ends_at_the_slash_outside_its_classes() {
    let text = "/[/}]\\//g;";
    assert_eq!(regex_end(text.as_bytes(), 0), Some(text.len() - 2));
    assert_eq!(regex_end(b"/ 2\n", 0), None);
}
