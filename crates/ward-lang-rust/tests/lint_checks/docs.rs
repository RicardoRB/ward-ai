//! The Markdown checks of doc comments on parsed Rust code: list continuations, broken links, footnotes, bare names and
//! links of code.

use crate::support::{reported, sure, unsure};

const LAZY: &str = "rust-doc-lazy-continuation";
const OVERINDENTED: &str = "rust-doc-overindented-list-items";
const BROKEN_LINK: &str = "rust-doc-broken-link";
const FOOTNOTES: &str = "rust-doc-suspicious-footnotes";
const MARKDOWN: &str = "rust-doc-markdown";
const LINK_CODE: &str = "rust-doc-link-code";

/// The doc lines, each written as a `///` comment before a function.
fn documented(lines: &[&str]) -> String {
    let comments: Vec<String> = lines.iter().map(|line| if line.is_empty() { "///".to_owned() } else { format!("/// {line}") }).collect();
    format!("{}\nfn f() {{}}\n", comments.join("\n"))
}

#[test]
fn a_line_less_indented_than_the_item_text_is_a_lazy_continuation() {
    assert_eq!(sure(LAZY, &documented(&["- item", "carried on"])), ["2:1"]);
    assert!(reported(OVERINDENTED, &documented(&["- item", "carried on"])).is_empty());
}

#[test]
fn a_line_more_indented_than_the_item_text_is_overindented() {
    assert_eq!(sure(OVERINDENTED, &documented(&["- item", "   carried on"])), ["2:1"]);
    assert!(reported(LAZY, &documented(&["- item", "   carried on"])).is_empty());
}

#[test]
fn a_line_aligned_with_the_item_text_is_neither() {
    let aligned = documented(&["- item", "  carried on"]);
    assert!(reported(LAZY, &aligned).is_empty());
    assert!(reported(OVERINDENTED, &aligned).is_empty());
}

#[test]
fn every_bullet_and_number_marker_starts_an_item() {
    for marker in ["-", "*", "+"] {
        assert_eq!(reported(LAZY, &documented(&[&format!("{marker} item"), "carried on"])).len(), 1, "{marker}");
    }
    for marker in ["1.", "1)", "12.", "123456789."] {
        let item = format!("{marker} item");
        assert_eq!(reported(LAZY, &documented(&[&item, "carried on"])).len(), 1, "{marker}");
    }
}

#[test]
fn a_number_of_ten_digits_or_without_a_closing_mark_is_no_marker() {
    for line in ["1234567890. item", "1 item", "1: item", ". item", "-item", "item"] {
        assert!(reported(LAZY, &documented(&[line, "carried on"])).is_empty(), "{line}");
    }
}

#[test]
fn the_text_of_an_item_starts_after_its_marker_and_up_to_four_spaces() {
    assert!(reported(LAZY, &documented(&["1. item", "   carried on"])).is_empty());
    assert_eq!(reported(LAZY, &documented(&["1. item", "  carried on"])).len(), 1);
    assert!(reported(OVERINDENTED, &documented(&["-    item", "     carried on"])).is_empty());
    assert_eq!(reported(OVERINDENTED, &documented(&["-    item", "      carried on"])).len(), 1);
}

#[test]
fn an_item_followed_by_more_than_four_spaces_is_code_and_its_text_starts_one_space_in() {
    assert!(reported(LAZY, &documented(&["-      code", "  carried on"])).is_empty());
    assert_eq!(reported(LAZY, &documented(&["-      code", "carried on"])).len(), 1);
    assert_eq!(reported(OVERINDENTED, &documented(&["-      code", "   carried on"])).len(), 1);
}

#[test]
fn a_nested_item_moves_the_column_the_text_must_align_with() {
    let lines = documented(&["- outer", "  - inner", "    carried on"]);
    assert!(reported(LAZY, &lines).is_empty());
    assert!(reported(OVERINDENTED, &lines).is_empty());
    assert_eq!(reported(LAZY, &documented(&["- outer", "  - inner", "  carried on"])).len(), 1);
}

#[test]
fn a_blank_line_or_a_heading_or_a_quote_or_a_table_ends_the_item() {
    for ender in ["", "# heading", "> quote", "| a | b |"] {
        assert!(reported(LAZY, &documented(&["- item", ender, "plain text"])).is_empty(), "{ender}");
    }
}

#[test]
fn a_blank_line_then_a_line_aligned_with_the_item_stays_in_the_item() {
    let lines = documented(&["- item", "", "  second paragraph", "next"]);
    assert_eq!(reported(LAZY, &lines).len(), 1);
    let outdented = documented(&["- item", "", "second paragraph", "next"]);
    assert!(reported(LAZY, &outdented).is_empty());
}

#[test]
fn a_code_fence_hides_its_lines_and_does_not_end_the_item() {
    for fence in ["```", "~~~"] {
        let hidden = documented(&["- item", fence, "code", fence]);
        assert!(reported(LAZY, &hidden).is_empty(), "{fence}");
        let after = documented(&["- item", fence, "code", fence, "  carried on", "plain"]);
        assert_eq!(sure(LAZY, &after), ["6:1"], "{fence}");
    }
    assert!(reported(LAZY, &documented(&["- item", "```", "code", "- fake", "tail"])).is_empty());
}

#[test]
fn a_line_without_an_item_before_it_is_never_a_continuation() {
    assert!(reported(LAZY, &documented(&["plain", "more"])).is_empty());
    assert!(reported(OVERINDENTED, &documented(&["plain", "   more"])).is_empty());
}

#[test]
fn separate_doc_runs_are_read_on_their_own() {
    let source = "/// - item\nfn a() {}\n/// carried on\nfn b() {}\n";
    assert!(reported(LAZY, source).is_empty());
    let block = "/** - item\ncarried on */\nfn a() {}\n";
    assert!(reported(LAZY, block).is_empty());
}

#[test]
fn a_link_target_that_breaks_across_two_lines_is_reported_at_its_first_line() {
    assert_eq!(sure(BROKEN_LINK, &documented(&["see [the guide](https://example.com/very", "long/path) now"])), ["1:1"]);
}

#[test]
fn a_link_that_closes_on_its_line_or_whose_next_line_is_code_is_not_broken() {
    assert!(reported(BROKEN_LINK, &documented(&["see [the guide](https://example.com/path) now", "more"])).is_empty());
    assert!(reported(BROKEN_LINK, &documented(&["see [the guide](https://example.com/very", "", "long) now"])).is_empty());
    assert!(reported(BROKEN_LINK, &documented(&["see [the guide](https://example.com/very", "```", "long", "```"])).is_empty());
    assert!(reported(BROKEN_LINK, &documented(&["see [the guide](https://example.com/very"])).is_empty());
}

#[test]
fn a_link_target_inside_code_or_a_quote_is_not_prose() {
    assert!(reported(BROKEN_LINK, &documented(&["```", "[a](https://example.com/very", "long)", "```"])).is_empty());
    assert!(reported(BROKEN_LINK, &documented(&["> [a](https://example.com/very", "long)"])).is_empty());
    assert!(reported(BROKEN_LINK, &documented(&["`[a](https://example.com/very`", "long)"])).is_empty());
    assert!(reported(BROKEN_LINK, &documented(&["[a]: https://example.com/very", "long"])).is_empty());
}

#[test]
fn an_indented_code_block_after_a_blank_line_is_not_prose_unless_it_is_in_a_list() {
    assert!(reported(BROKEN_LINK, &documented(&["text", "", "    [a](https://example.com/very", "    long)"])).is_empty());
    let in_list = documented(&["- item", "", "    [a](https://example.com/very", "    long)"]);
    assert_eq!(reported(BROKEN_LINK, &in_list).len(), 1);
    let not_after_blank = documented(&["text", "    [a](https://example.com/very", "    long)"]);
    assert_eq!(reported(BROKEN_LINK, &not_after_blank).len(), 1);
}

#[test]
fn a_block_comment_is_read_line_by_line() {
    let source = "/** see [a](https://example.com/very\n * long) now\n */\nfn f() {}\n";
    assert_eq!(reported(BROKEN_LINK, source).len(), 1);
}

#[test]
fn a_footnote_reference_without_a_definition_is_reported_at_its_line() {
    assert_eq!(sure(FOOTNOTES, &documented(&["a claim[^1] here", "more"])), ["1:1"]);
    assert_eq!(sure(FOOTNOTES, &documented(&["fine", "a claim[^2] here"])), ["2:1"]);
}

#[test]
fn a_defined_footnote_an_escaped_reference_or_a_definition_line_is_fine() {
    assert!(reported(FOOTNOTES, &documented(&["a claim[^1] here", "", "[^1]: the note"])).is_empty());
    assert!(reported(FOOTNOTES, &documented(&["a claim\\[^1] here"])).is_empty());
    assert!(reported(FOOTNOTES, &documented(&["[^1]: the note"])).is_empty());
    assert_eq!(reported(FOOTNOTES, &documented(&["a claim[^1] here", "[^2]: the note"])).len(), 1);
    assert!(reported(FOOTNOTES, &documented(&["`a claim[^1] here`"])).is_empty());
}

#[test]
fn a_footnote_in_code_or_a_quote_is_not_a_reference() {
    assert!(reported(FOOTNOTES, &documented(&["```", "claim[^1]", "```"])).is_empty());
    assert!(reported(FOOTNOTES, &documented(&["> claim[^1]"])).is_empty());
}

#[test]
fn a_name_that_looks_like_an_item_outside_backticks_is_a_guess_at_its_line() {
    for word in ["snake_case", "a::path", "call()", "CamelCase2", "MyType", "https://example.com", "http://example.com", "Foo::bar()", "my_mod::thing"] {
        assert_eq!(unsure(MARKDOWN, &documented(&[&format!("use {word} here")])), ["1:1"], "{word}");
        assert!(sure(MARKDOWN, &documented(&[&format!("use {word} here")])).is_empty(), "{word}");
    }
}

#[test]
fn plain_words_and_known_plain_names_are_not_reported() {
    for word in ["plain", "Plain", "GitHub", "iOS", "KiB", "NaN", "OAuth", "OpenGL", "HTTP", "ID", "_", "a-b_c", "x\\_y", "end.", "::", "3d", "e.g.", "1.5"] {
        assert!(reported(MARKDOWN, &documented(&[&format!("use {word} here")])).is_empty(), "{word}");
    }
}

#[test]
fn a_name_in_backticks_a_fence_a_quote_or_a_link_target_is_not_reported() {
    for line in ["use `snake_case` here", "use ``a`b_c`` here", "[the guide](https://example.com/some_path) here", "<https://example.com> here", "> snake_case here", "[snake_case]: target"] {
        assert!(reported(MARKDOWN, &documented(&[line])).is_empty(), "{line}");
    }
    assert!(reported(MARKDOWN, &documented(&["```", "snake_case", "```"])).is_empty());
    assert!(reported(MARKDOWN, &documented(&["~~~", "snake_case", "~~~"])).is_empty());
    assert_eq!(reported(MARKDOWN, &documented(&["use `unclosed snake_case"])).len(), 1);
    assert_eq!(reported(MARKDOWN, &documented(&["use `a` and snake_case here"])).len(), 1);
    assert_eq!(reported(MARKDOWN, &documented(&["use ``a`` and `b` snake_case"])).len(), 1);
}

#[test]
fn punctuation_around_a_name_does_not_hide_it_and_a_bare_colon_is_dropped() {
    for word in ["(snake_case)", "snake_case.", "snake_case,", "snake_case:", "\"snake_case\"", "'snake_case'", ":snake_case", "snake_case()."] {
        assert_eq!(reported(MARKDOWN, &documented(&[&format!("use {word} here")])).len(), 1, "{word}");
    }
}

#[test]
fn camel_case_needs_two_capitals_and_a_lowercase_letter_and_forgives_a_plural() {
    for word in ["HashMap", "HashMaps", "XMLParser", "SpecIfied"] {
        assert_eq!(reported(MARKDOWN, &documented(&[&format!("use {word} here")])).len(), 1, "{word}");
    }
    for word in ["Hash", "HTTP", "URLs", "FOOSes", "SIFified", "SIMPLIFIED", "lowerCase", "1Abc", "Ab-Cd"] {
        assert!(reported(MARKDOWN, &documented(&[&format!("use {word} here")])).is_empty(), "{word}");
    }
}

#[test]
fn a_code_span_that_is_the_whole_text_of_a_link_next_to_another_span_is_reported() {
    for line in ["[`a`](x)`b`", "[`a`]`b`", "`b`[`a`](x)", "`b`[`a`]", "[`a`][label]`b`", "[`a`][label] `b` and [`c`](y)`d`"] {
        assert_eq!(sure(LINK_CODE, &documented(&[line])), ["1:1"], "{line}");
    }
}

#[test]
fn a_link_of_code_that_stands_apart_from_other_code_is_fine() {
    for line in ["[`a`](x) `b`", "`b` [`a`](x)", "[`a`](x)", "[a](x)`b`", "\\[`a`](x)`b`", "[`a` b](x)`b`", "`a` `b`"] {
        assert!(reported(LINK_CODE, &documented(&[line])).is_empty(), "{line}");
    }
}
