//! The character ranges and names that `fstring` reads from f-string tokens.
use ward_lang_python::domain::fstring::{literal_choices, names, represented, skip_string};

fn chars(token: &str) -> Vec<char> {
    token.chars().collect()
}

fn read(token: &str) -> Vec<String> {
    names(&chars(token)).into_iter().map(|used| used.name).collect()
}

fn skipped(text: &str, open: usize) -> usize {
    skip_string(&chars(text), open)
}

fn conditions(token: &str) -> Vec<(usize, usize)> {
    literal_choices(&chars(token))
}

#[test]
fn a_representation_conversion_reports_the_range_of_its_expression() {
    let token = r#"f"{a!r} {c!a:>5}""#;
    assert_eq!(represented(&chars(token)), [(3, 4), (9, 10)]);
}

#[test]
fn only_the_r_and_a_conversions_alone_or_before_a_spec_are_representations() {
    assert!(represented(&chars(r#"f"{d!s} {e!rx} {g} {h:r}""#)).is_empty());
}

#[test]
fn doubled_braces_are_text_when_finding_representations() {
    assert_eq!(represented(&chars(r#"f"x{{b!r}} {c!a}""#)), [(12, 13)]);
    assert_eq!(represented(&chars(r#"f"x{{{a!r}""#)), [(6, 7)]);
}

#[test]
fn a_choice_between_two_literals_reports_the_range_of_its_condition() {
    assert_eq!(conditions(r#"f"{'a' if x else 'b'}""#), [(9, 12)]);
    assert_eq!(conditions(r#"f"{  'a'  if  x  else  'b'  :>5}""#), [(12, 17)]);
}

#[test]
fn doubled_braces_are_text_when_finding_choices() {
    assert_eq!(conditions(r#"f"x{{{'a' if c else 'b'}""#), [(12, 15)]);
    assert!(conditions(r#"f"{{'a' if c else 'b'}}""#).is_empty());
}

#[test]
fn a_conditional_that_is_not_a_choice_between_two_literals_reports_nothing() {
    assert!(conditions(r#"f"{x if c else 'b'}""#).is_empty());
    assert!(conditions(r#"f"{'a' ifx else 'b'}""#).is_empty());
    assert!(conditions(r#"f"{'a' in x else 'b'}""#).is_empty());
    assert!(conditions(r#"f"{'a' if x or 'b'}""#).is_empty());
    assert!(conditions(r#"f"{'a' if x else 'b' + y}""#).is_empty());
    assert!(conditions(r#"f"{'a' if x else y}""#).is_empty());
}

#[test]
fn the_condition_may_hold_string_literals_and_every_field_is_checked() {
    let token = r#"f"{'a' if d['k\'x'] else 'b'} {'c' if y else 'd'}""#;
    assert_eq!(conditions(token), [(9, 20), (37, 40)]);
}

#[test]
fn a_nested_field_of_a_format_spec_does_not_extend_the_text_after_it() {
    assert_eq!(read(r#"f"{x:{w}abc}""#), ["x", "w"]);
    assert_eq!(read(r#"f"{x:>{w}d} {y:{h}{p}z}""#), ["x", "w", "y", "h", "p"]);
}

#[test]
fn a_word_of_two_letters_before_a_quote_that_is_no_prefix_stays_a_name() {
    assert_eq!(read(r#"f"{ab'x'}""#), ["ab"]);
}

#[test]
fn a_string_skips_to_the_quote_that_closes_it() {
    assert_eq!(skipped("'ab' + c", 0), 4);
    assert_eq!(skipped("x'ab'", 1), 5);
    assert_eq!(skipped("'ab", 0), 3);
    assert_eq!(skipped("'", 0), 1);
}

#[test]
fn a_backslash_keeps_the_next_character_in_the_string() {
    assert_eq!(skipped(r"'a\'b' c", 0), 6);
    assert_eq!(skipped(r"'a\\' c", 0), 5);
}

#[test]
fn a_triple_quoted_string_ends_at_its_closing_triple() {
    assert_eq!(skipped("'''a'b''c''' d", 0), 12);
    assert_eq!(skipped("'''a''", 0), 6);
    assert_eq!(skipped("'''a'b'", 0), 7);
    assert_eq!(skipped("x'''a'''y", 1), 8);
}

#[test]
fn an_empty_string_is_not_the_start_of_a_triple() {
    assert_eq!(skipped("''x'y", 0), 2);
    assert_eq!(skipped("''x'y", 1), 4);
}

#[test]
fn a_number_does_not_hide_the_names_around_it() {
    assert_eq!(read(r#"f"{1.5 + x} {a - 2 * b}""#), ["x", "a", "b"]);
}
