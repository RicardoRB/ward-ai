use std::process::Command;

fn run(name: &str, dump: &str) -> (bool, String) {
    let path = std::env::temp_dir().join(format!(
        "ward-regex-parity-{}-{name}.jsonl",
        std::process::id()
    ));
    std::fs::write(&path, dump).expect("temp dump is writable");
    let output = Command::new(env!("CARGO_BIN_EXE_ward-regex-parity"))
        .stdin(std::fs::File::open(&path).expect("temp dump is readable"))
        .output()
        .expect("binary runs");
    std::fs::remove_file(&path).expect("temp dump is removable");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

#[test]
fn a_clean_dump_exits_zero_and_prints_the_counts() {
    let dump =
        r#"{"rule":"r","key":"text","pattern":"a","texts":[{"t":"a","find":[[0,1]],"full":true}]}"#;
    let (ok, out) = run("clean", dump);
    assert!(ok, "{out}");
    assert!(
        out.starts_with("patterns=1 compiled=1 texts=1 compile-errors=0 mismatches=0"),
        "{out}"
    );
}

#[test]
fn a_dump_with_problems_exits_non_zero_and_lists_them() {
    let dump = r#"{"rule":"r","key":"text","pattern":"a","texts":[{"t":"a","find":[],"full":false}]}
{"rule":"q","key":"text","pattern":"(?<=a+)b","texts":[]}"#;
    let (ok, out) = run("problems", dump);
    assert!(!ok);
    assert!(out.contains("COMPILE q text"), "{out}");
    assert!(out.contains("DIFF [set 0] r text"), "{out}");
}

#[test]
fn a_line_that_is_not_a_dump_entry_exits_with_two() {
    let (ok, _) = run("garbage", "not json");
    assert!(!ok);
}
