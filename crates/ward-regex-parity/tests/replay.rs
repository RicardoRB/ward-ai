use ward_regex_parity::replay;

/// The real dump: copy the file `RegexParityDumpTest` wrote to `ward-regex-dump.jsonl` in the
/// temp directory. Without it the replay of the real dump is skipped.
#[test]
fn every_dumped_pattern_compiles_and_matches_like_java() {
    let path = std::env::temp_dir().join("ward-regex-dump.jsonl");
    let Ok(dump) = std::fs::read_to_string(path) else {
        eprintln!("no ward-regex-dump.jsonl in the temp dir; skipping the replay of the real dump");
        return;
    };
    let report = replay(&dump).expect("dump parses");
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
    assert!(replay(dump).expect("dump parses").is_clean());
}

#[test]
fn a_pattern_fancy_regex_cannot_compile_is_reported() {
    let dump = r#"{"rule":"r","key":"text","pattern":"(?<=a{1,3})b","texts":[]}"#;
    assert_eq!(replay(dump).expect("dump parses").compile_errors.len(), 1);
}

#[test]
fn a_difference_in_positions_is_reported() {
    let dump = r#"{"rule":"r","key":"text","pattern":"a","texts":[{"t":"a","find":[[0,2]],"full":false}]}"#;
    let report = replay(dump).expect("dump parses");
    assert_eq!(report.mismatches.len(), 1);
    assert_eq!(report.mismatches_by_set[0], 1);
}

#[test]
fn java_semantics_of_dollar_dot_and_word_classes_are_applied() {
    // Java: `$` matches before the final newline, `.` skips `\r`, `\w` is ASCII.
    let dump = r#"{"rule":"r","key":"text","pattern":"a$","texts":[{"t":"a\n","find":[[0,1]],"full":false}]}
{"rule":"r","key":"text","pattern":"a.b","texts":[{"t":"a\rb","find":[],"full":false,"set":4}]}
{"rule":"r","key":"text","pattern":"\\w","texts":[{"t":"\u00e9","find":[],"full":false,"set":2}]}"#;
    assert!(replay(dump).expect("dump parses").is_clean());
}
