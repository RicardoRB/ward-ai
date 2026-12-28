//! #1406: the sequences of `jvm_index_cases.rs` with a full check after every step, warm and cold.
use crate::configuration;
use crate::edited_project::{Edit, Project};
use crate::jvm_index_cases::{RULES, Sequence, Step, a_class_added_and_removed, a_class_moved_between_files, a_file_that_stops_parsing_and_is_repaired, an_edited_package_info, edits_of_one_file, index_counts, named, two_files_that_declare_one_class};

/// The findings of a full check of `project`, the files its index parsed and the files it has.
fn checked(project: &Project, step: &str) -> (Vec<String>, Vec<String>, usize, usize) {
    let (found, _, log) = project.run();
    let (parsed, files) = index_counts(&log, step);
    let values: Vec<serde_json::Value> = found.iter().map(|finding| serde_json::from_str(finding).expect("finding")).collect();
    (found, named(&values), parsed, files)
}

fn follow(sequences: Vec<Sequence>) {
    for sequence in sequences {
        let warm = Project::new(sequence.files);
        for (path, text) in &configuration("**/*", RULES) {
            warm.write(path, text);
        }
        let mut present: Vec<&str> = sequence.files.iter().map(|(path, _)| *path).collect();
        let (_, found, parsed, _) = checked(&warm, sequence.project);
        assert_eq!(found, sequence.found, "{}: before any edit", sequence.project);
        assert_eq!(parsed, present.len(), "{}: the first run parses every file", sequence.project);
        for step in sequence.steps {
            let what = format!("{}, {}", sequence.project, step.name);
            step.edits.iter().for_each(|edit| warm.apply(edit));
            Sequence::follow(&mut present, &step.edits);
            let (report, found, parsed, files) = checked(&warm, &what);
            let (cold, _, all, _) = checked(&warm.cold(), &what);
            assert_eq!(report, cold, "{what}: warm and cold differ");
            assert_eq!(found, step.found, "{what}: the findings");
            assert_eq!((parsed, files, all), (step.parsed, present.len(), present.len()), "{what}: parsed, files and parsed cold");
            let (again, _, parsed, _) = checked(&warm, &what);
            assert_eq!((again, parsed), (report, step.broken), "{what}: a run without an edit");
        }
    }
}

#[test]
fn an_edit_of_one_jvm_file_parses_that_file_for_the_class_models_and_the_findings_follow() {
    follow(edits_of_one_file());
}

#[test]
fn a_jvm_class_added_and_removed_parses_its_file_and_the_files_that_declare_with_its_name() {
    follow(a_class_added_and_removed());
}

#[test]
fn a_jvm_class_moved_between_files_is_read_from_its_new_file() {
    follow(a_class_moved_between_files());
}

#[test]
fn of_two_jvm_files_that_declare_one_class_the_winner_is_read_until_it_is_deleted() {
    follow(two_files_that_declare_one_class());
}

#[test]
fn an_edited_package_info_is_parsed_alone_and_the_findings_of_its_package_follow() {
    follow(an_edited_package_info());
}

#[test]
fn a_jvm_file_that_stops_parsing_is_parsed_in_every_run_until_it_is_repaired() {
    follow(a_file_that_stops_parsing_and_is_repaired());
}

/// A call whose finding depends on an annotation of the file that declares the method: the
/// annotation is added, removed and added again.
fn annotated(project: &'static str, files: &'static [(&'static str, &'static str)], callee: &'static str, texts: [&'static str; 2], found: &'static [&'static str]) -> Sequence {
    let [plain, marked] = texts;
    let step = |name, text, parsed, found| Step { name, edits: vec![Edit::Write(callee, text)], parsed, broken: 0, found };
    Sequence {
        project,
        files,
        found: &[],
        steps: vec![
            step("annotation added", marked, 1, found),
            // Both texts have a stored entry.
            step("annotation removed", plain, 0, &[]),
            step("annotation restored", marked, 0, found),
        ],
    }
}

const KOTLIN_REPO: &str = "src/main/kotlin/lib/Repo.kt";
const KOTLIN_PLAIN: &str = "package lib\n\nclass Repo {\n    fun save(): Int = 1\n}\n";
const KOTLIN_CHECKED: &str = "package lib\n\nimport javax.annotation.CheckReturnValue\n\nclass Repo {\n    @CheckReturnValue\n    fun save(): Int = 1\n}\n";
const KOTLIN_CALL: &str = "package shop\n\nimport lib.Repo\n\nclass Run {\n    fun run(repo: Repo) {\n        repo.save()\n    }\n}\n";

#[test]
fn an_annotation_of_a_kotlin_method_in_another_file_is_part_of_the_cache_key() {
    let files = &[("src/main/kotlin/shop/Run.kt", KOTLIN_CALL), (KOTLIN_REPO, KOTLIN_PLAIN)];
    follow(vec![annotated("kotlin", files, KOTLIN_REPO, [KOTLIN_PLAIN, KOTLIN_CHECKED], &["kotlin/ignored-return-value Run.kt:7"])]);
}

const JAVA_LIB: &str = "src/main/java/lib/Lib.java";
const LIB_PLAIN: &str = "package lib;\n\nimport org.jspecify.annotations.NullMarked;\nimport org.jspecify.annotations.Nullable;\n\n@NullMarked\npublic class Lib {\n    public static void take(@Nullable String text) {}\n}\n";
const LIB_STRICT: &str = "package lib;\n\nimport org.jspecify.annotations.NullMarked;\n\n@NullMarked\npublic class Lib {\n    public static void take(String text) {}\n}\n";
const JAVA_CALL: &str = "package shop;\n\nimport lib.Lib;\n\nclass Caller {\n    void run() {\n        Lib.take(null);\n    }\n}\n";

#[test]
fn a_parameter_annotation_of_a_java_method_in_another_file_is_part_of_the_cache_key() {
    let files = &[("src/main/java/shop/Caller.java", JAVA_CALL), (JAVA_LIB, LIB_PLAIN)];
    // Without its `@Nullable` the parameter takes no null.
    follow(vec![annotated("java", files, JAVA_LIB, [LIB_PLAIN, LIB_STRICT], &["java/pass-nullable Caller.java:7"])]);
}

const BOX: &str = "package lib;\n\nimport org.jspecify.annotations.NullMarked;\n\n@NullMarked\npublic class Box {\n    public static void put(Missing channel, String name) {}\n    public static void put(Box base, String name) {}\n}\n";
const BOX_CALL: &str = "package shop;\n\nimport lib.Box;\n\nclass Caller {\n    void run(@javax.annotation.Nullable Box box) {\n        Box.put(box, \"x\");\n    }\n}\n";
const MISSING: &str = "src/main/java/lib/Missing.java";

/// While the type of one overload is unknown, a call of the name is told nothing of its
/// parameters; the class that the type names is added, removed and added again.
#[test]
fn a_java_type_that_appears_and_goes_away_changes_what_an_overload_beside_it_reports() {
    let files: &'static [(&str, &str)] = &[("src/main/java/shop/Caller.java", BOX_CALL), ("src/main/java/lib/Box.java", BOX)];
    let missing = || Edit::Write(MISSING, "package lib;\n\npublic class Missing {}\n");
    let step = |name, edit, parsed, found| Step { name, edits: vec![edit], parsed, broken: 0, found };
    let reported: &'static [&str] = &["java/pass-nullable Caller.java:7"];
    follow(vec![Sequence {
        project: "unknown-type",
        files,
        found: &[],
        steps: vec![
            step("class added", missing(), 2, reported),
            step("class removed", Edit::Remove(MISSING), 1, &[]),
            step("class restored", missing(), 1, reported),
        ],
    }]);
}
