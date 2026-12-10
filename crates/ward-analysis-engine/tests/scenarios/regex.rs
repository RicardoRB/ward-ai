//! Given any rule pattern and a text that ends in a newline or holds non-ASCII letters, digits or
//! `\r`, when the engine matches it, then the match positions equal `java.util.regex` (the replay
//! of #1038 lives in ward-regex-parity and runs through the same `java_compat`).
use ward_analysis_engine::domain::regex::JavaRegex;

fn spans(pattern: &str, text: &str) -> Vec<(usize, usize)> {
    JavaRegex::new(pattern).expect("compiles").find_all(text)
}

#[test]
fn dollar_matches_before_a_final_line_terminator() {
    assert_eq!(spans("a$", "a\n"), [(0, 1)]);
    assert_eq!(spans("a$", "a\r\n"), [(0, 1)]);
    assert_eq!(spans("a$", "a\nb"), Vec::<(usize, usize)>::new());
}

#[test]
fn dot_does_not_match_a_carriage_return_or_the_unicode_separators() {
    assert_eq!(spans("a.b", "a\rb"), Vec::<(usize, usize)>::new());
    assert_eq!(spans("a.b", "a\u{2028}b"), Vec::<(usize, usize)>::new());
    assert_eq!(spans("a.b", "a\u{e9}b"), [(0, 3)]);
}

#[test]
fn word_digit_and_space_classes_are_ascii() {
    assert_eq!(spans(r"\w+", "caf\u{e9} x"), [(0, 3), (5, 6)]);
    assert_eq!(spans(r"\d", "\u{663}7"), [(1, 2)]);
    assert_eq!(spans(r"\s", "\u{a0} "), [(1, 2)]);
}

#[test]
fn word_boundaries_count_code_points_and_are_ascii() {
    // Since JDK 19 `\b` agrees with `\w`: an accented letter is not a word character.
    assert_eq!(spans(r"\bfoo\b", "\u{e9}foo foo"), [(1, 4), (5, 8)]);
}

#[test]
fn positions_are_code_points_not_bytes() {
    assert_eq!(spans("b", "\u{1f600}ab"), [(2, 3)]);
}

#[test]
fn is_match_finds_anywhere_and_a_pattern_that_cannot_compile_is_an_error() {
    let regex = JavaRegex::new("^import ").expect("compiles");
    assert!(regex.is_match("import x"));
    assert!(!regex.is_match("x import"));
    assert_eq!(regex.pattern(), "^import ");
    assert!(JavaRegex::new("(").is_err());
}

/// Measures what the look-arounds that replace `\b` cost on a large file. Run it with
/// `cargo test -p ward-analysis-engine --release --test scenarios word_boundary_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn word_boundary_cost_on_a_large_file() {
    use std::time::Instant;
    let line = "public static void handleRequest(String request) { return foo + bar; } // foo\n";
    let text = line.repeat(60_000);
    let megabytes = text.len() / 1_000_000;
    for pattern in [
        "foo",
        r"\bfoo\b",
        r"\w+\(",
        r"\b(foo|bar)\b",
        r"^\s*public\b.*$",
    ] {
        let regex = ward_analysis_engine::domain::regex::JavaRegex::new(pattern).expect("pattern");
        let start = Instant::now();
        let found = regex.find_all(&text).len();
        println!(
            "{pattern:<22} {found:>8} matches in {:>7.1} ms on {megabytes} MB",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
}
