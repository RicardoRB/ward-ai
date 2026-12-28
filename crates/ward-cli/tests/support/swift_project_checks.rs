//! The warm and cold runs of the Swift project checks after edits of what another file does or
//! declares.
use crate::configuration;
use crate::edited_project::Project;

/// Runs `rule` on the two files, then gives the second file each text in turn and compares the
/// warm run with a cold one. The first file has a finding when the text says so.
fn other_file_edits(rule: &str, (path, text): (&str, &str), other: &str, edits: &[(&str, bool)]) {
    let warm = Project::new(&[(path, text), (other, edits[0].0)]);
    for (file, configured) in &configuration("**/*.swift", rule) {
        warm.write(file, configured);
    }
    for (step, reported) in edits {
        warm.write(other, step);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{step}: warm and cold differ");
        assert_eq!(!found.is_empty(), *reported, "{step}: {found:?}");
    }
}

#[test]
fn swift_function_used_as_a_value_in_another_file_is_part_of_the_cache_key() {
    let jobs = ("Jobs.swift", "struct Jobs {\n    static func load() async {}\n}\n");
    let calls = "func start() async {\n    await Jobs.load()\n}\n";
    let passes = "func start() {\n    run(Jobs.load)\n}\n";
    other_file_edits("swift.async-without-await", jobs, "User.swift", &[(calls, true), (passes, false), (calls, true), (passes, false)]);
}

#[test]
fn swift_setter_requirement_in_another_file_is_part_of_the_cache_key() {
    let badge = ("Badge.swift", "struct Badge: Titled {\n    var title: String {\n        get { \"\" }\n        set {}\n    }\n}\n");
    let reads = "protocol Titled {\n    var title: String { get }\n}\n";
    let asks = "protocol Titled {\n    var title: String { get set }\n}\n";
    other_file_edits("swift.unused-setter-value", badge, "Titled.swift", &[(reads, true), (asks, false), (reads, true), (asks, false)]);
}
