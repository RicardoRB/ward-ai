//! The comparison of a corpus report with the committed one, line by line but for the `#` header
//! (#1031). The TypeScript, JavaScript, Java, Kotlin and Swift corpus tests include this file with
//! `#[path]`.

use std::collections::BTreeMap;

/// The lines of a committed report without its `#` header.
pub fn committed_rows(text: &str) -> Vec<String> {
    text.lines().filter(|line| !line.starts_with('#')).map(str::to_owned).collect()
}

/// The lines of `report` that the committed report does not hold as they are, each with the committed
/// line of its row (`key` names the row of a line), printed as it differs.
pub fn differing_rows(report: &[String], committed: &[String], key: impl Fn(&str) -> String) -> Vec<String> {
    let theirs: BTreeMap<String, &String> = committed.iter().map(|line| (key(line), line)).collect();
    let differing: Vec<String> = report
        .iter()
        .filter(|ours| theirs.get(&key(ours)).is_none_or(|committed| committed != ours))
        .map(|ours| format!("ours {ours} | committed {}", theirs.get(&key(ours)).map_or("-", |line| line.as_str())))
        .collect();
    differing.iter().for_each(|line| eprintln!("  differs: {line}"));
    differing
}
