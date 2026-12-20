//! The `api-compat/<language>/<fixture>` pairs (`baseline`, `revision`) of the language crates: each
//! fixture gives the changes of its `expected.txt`, one `path:line:column api-compat:kind message`
//! line per change, in order.

use std::fs;
use std::path::Path;
use ward_analysis_api::domain::api::ApiType;
use ward_native_gates::domain::api_compat::{ApiChange, compare};

/// One line per change: its place, kind and message.
pub fn change_lines(changes: &[ApiChange]) -> Vec<String> {
    changes
        .iter()
        .map(|c| format!("{}:{}:{} api-compat:{} {}", c.location.path, c.location.line, c.location.column, c.kind, c.message()))
        .collect()
}

/// Checks every fixture folder below `root` against its `expected.txt`, reading each side with
/// `read`; returns how many fixtures it checked.
pub fn check_fixtures(root: &Path, read: impl Fn(&Path) -> Vec<ApiType>) -> usize {
    let mut dirs: Vec<_> = fs::read_dir(root).expect("fixtures").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in &dirs {
        let changes = compare(&read(&dir.join("baseline")), &read(&dir.join("revision")), &|_| true);
        let expected = fs::read_to_string(dir.join("expected.txt")).expect("expected.txt");
        assert_eq!(change_lines(&changes), expected.lines().collect::<Vec<_>>(), "fixture {}", dir.display());
    }
    dirs.len()
}
