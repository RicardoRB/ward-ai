use super::*;
use crate::domain::duplicates::Interner;
use ward_analysis_api::domain::ir::AnalysisLanguage;

fn token(value: &str, at: [usize; 6]) -> Token {
    let [start_line, start_column, end_line, end_column, start_offset, end_offset] = at;
    let span = Span::new(start_line, start_column, end_line, end_column, start_offset, end_offset).expect("span");
    Token { value: value.to_owned(), span }
}

/// The values and spans of the entry of `tokens`.
fn round_trip(tokens: &[Token]) -> Vec<Token> {
    let text = encode(tokens);
    let found = decode(&text).expect("an entry");
    found.tokens.iter().map(|(place, span)| Token { value: found.values[*place].to_owned(), span: *span }).collect()
}

/// Tokens of every shape: on the line of the one before, on a later line, spanning lines, with a
/// value that is a placeholder or longer than its span, with other columns than offsets, before the
/// one before, and with text that is not ASCII.
fn every_shape() -> Vec<Token> {
    vec![
        token("Identifier\u{0}let", [1, 1, 1, 4, 0, 3]),
        token("<identifier>", [1, 5, 1, 6, 4, 5]),
        token("<literal>", [3, 9, 3, 19, 20, 30]),
        token("Text\u{0}one\ntwo", [3, 20, 4, 4, 31, 38]),
        token("NEWLINE", [4, 4, 4, 4, 38, 38]),
        token("Name\u{0}año 🎈", [7, 3, 7, 8, 60, 65]),
        token("Name\u{0}año 🎈", [7, 12, 7, 13, 66, 67]),
        token("Back", [2, 1, 2, 2, 8, 9]),
        token("Narrow", [9, 5, 9, 6, 90, 99]),
        token("Far", [100_000, 4_000, 100_001, 2, 3_000_000, 3_000_010]),
    ]
}

#[test]
fn an_entry_gives_back_every_token_of_every_shape() {
    let tokens = every_shape();
    assert_eq!(round_trip(&tokens), tokens);
}

#[test]
fn inclusive_end_columns_cost_no_more_and_come_back_as_they_were() {
    let tokens = [token("a", [1, 1, 1, 1, 0, 1]), token("b", [1, 3, 1, 4, 2, 4]), token("c", [2, 1, 2, 1, 5, 6])];
    assert_eq!(round_trip(&tokens), tokens);
    let one = [tokens[0].clone()];
    let two = [one[0].clone(), token("a", [1, 3, 1, 3, 2, 3])];
    assert_eq!(encode(&two).len() - encode(&one).len(), 3);
}

#[test]
fn a_file_without_tokens_has_an_entry_without_tokens() {
    assert_eq!(round_trip(&[]), []);
}

#[test]
fn the_ids_of_an_entry_are_those_of_its_tokens() {
    let tokens = every_shape();
    let text = encode(&tokens);
    let found = decode(&text).expect("an entry");
    let mut fresh = Interner::default();
    let mut read = Interner::default();
    assert_eq!(read.table(&found.values, &found.tokens), Some(fresh.file(&tokens)));
    assert_eq!(read.table(&found.values[..1], &found.tokens), None, "a place outside the table");
}

#[test]
fn a_token_that_follows_on_its_line_costs_three_bytes() {
    let one = [token("a", [1, 1, 1, 2, 0, 1])];
    let two = [one[0].clone(), token("a", [1, 3, 1, 4, 2, 3])];
    assert_eq!(encode(&two).len() - encode(&one).len(), 3);
}

#[test]
fn a_cut_or_altered_entry_is_refused() {
    let text = encode(&every_shape());
    for length in (0..text.len()).filter(|length| text.is_char_boundary(*length)) {
        assert!(decode(&text[..length]).is_none(), "cut at {length}");
    }
    assert!(decode(&text.replacen("let", "var", 1)).is_none());
    assert!(decode(&format!("{text}0")).is_none());
}

#[test]
fn a_body_that_is_not_an_entry_is_refused_even_under_its_own_digest() {
    let text = encode(&every_shape());
    let body = decode_summary(&text).expect("body");
    let refused = |body: &str| decode(&encode_summary(body)).is_none();
    for length in (0..body.len()).filter(|length| body.is_char_boundary(*length)) {
        assert!(refused(&body[..length]), "cut at {length}");
    }
    assert!(refused(&format!("{body}0")), "bytes after the last token");
    assert!(!refused("\u{1}\u{1}a\u{0}\u{1}\u{0}\u{0}\u{1}"), "one token");
    assert!(refused("\u{0}\u{0}\u{1}\u{0}\u{0}\u{1}"), "a token of a value that the table does not have");
    assert!(refused("\u{1}\u{1}a\u{2}\u{0}"), "a column convention that does not exist");
    assert!(refused("\u{1}\u{1}a\u{0}\u{1}\u{0}\u{3}\u{1}"), "a shape that does not exist");
    assert!(refused("\u{1}\u{1}a\u{0}\u{1}\u{0}\u{4}\u{1}"), "an offset before the start of the text");
}

#[test]
fn the_key_changes_with_each_of_its_parts() {
    let unit = |path: &str, language, text: &str| SourceUnit::new(path, language, text).expect("unit");
    let java = unit("A.java", AnalysisLanguage::Java, "class A {}");
    let options = DuplicateCodeOptions::parse("").expect("options");
    let base = key("1", &java, &options);
    let others = [
        key("2", &java, &options),
        key("1", &unit("B.java", AnalysisLanguage::Java, "class A {}"), &options),
        key("1", &unit("A.java", AnalysisLanguage::Kotlin, "class A {}"), &options),
        key("1", &unit("A.java", AnalysisLanguage::Java, "class B {}"), &options),
        key("1", &java, &DuplicateCodeOptions { ignore_literals: true, ..options }),
        key("1", &java, &DuplicateCodeOptions { ignore_identifiers: true, ..options }),
        key("1", &java, &DuplicateCodeOptions { ignore_annotations: true, ..options }),
    ];
    let mut all: Vec<&String> = others.iter().chain([&base]).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), others.len() + 1);
    let same = DuplicateCodeOptions { min_tokens: 5, max_duplicated_percent: 3, ..options };
    assert_eq!(key("1", &java, &same), base, "the limits of the report change no token");
}
