use ward_regex_parity::replay;

/// The real dump: set `WARD_REGEX_DUMP` to the file `RegexParityDumpTest` wrote.
#[test]
fn every_dumped_pattern_compiles_and_matches_like_java() {
    let Ok(path) = std::env::var("WARD_REGEX_DUMP") else {
        eprintln!("WARD_REGEX_DUMP is not set; skipping the replay of the real dump");
        return;
    };
    let report = replay(&std::fs::read_to_string(path).expect("dump is readable"));
    assert!(report.patterns > 0, "the dump holds no pattern");
    assert!(
        report.is_clean(),
        "{:#?}",
        (report.compile_errors, report.mismatches)
    );
}

#[test]
fn a_matching_pattern_is_clean() {
    let dump = r#"{"rule":"r","key":"text","pattern":"a+b","texts":[{"t":"xaab","find":[[1,4]],"full":false}]}"#;
    assert!(replay(dump).is_clean());
}

#[test]
fn a_pattern_fancy_regex_cannot_compile_is_reported() {
    let dump = r#"{"rule":"r","key":"text","pattern":"(?<=a{1,3})b","texts":[]}"#;
    assert_eq!(replay(dump).compile_errors.len(), 1);
}

#[test]
fn a_difference_in_positions_is_reported() {
    let dump = r#"{"rule":"r","key":"text","pattern":"a","texts":[{"t":"a","find":[[0,2]],"full":false}]}"#;
    let report = replay(dump);
    assert_eq!(report.mismatches.len(), 1);
    assert_eq!(report.mismatches_by_set[0], 1);
}

#[test]
fn java_semantics_of_dollar_dot_and_word_classes_are_applied() {
    // Java: `$` matches before the final newline, `.` skips `\r`, `\w` is ASCII.
    let dump = r#"{"rule":"r","key":"text","pattern":"a$","texts":[{"t":"a\n","find":[[0,1]],"full":false}]}
{"rule":"r","key":"text","pattern":"a.b","texts":[{"t":"a\rb","find":[],"full":false,"set":4}]}
{"rule":"r","key":"text","pattern":"\\w","texts":[{"t":"\u00e9","find":[],"full":false,"set":2}]}"#;
    assert!(replay(dump).is_clean());
}
