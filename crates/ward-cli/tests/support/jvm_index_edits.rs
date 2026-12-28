//! #1406: the sequences of `jvm_index_cases.rs` with a full check after every step, warm and cold.
use crate::configuration;
use crate::edited_project::Project;
use crate::jvm_index_cases::{RULES, Sequence, a_class_added_and_removed, a_class_moved_between_files, a_file_that_stops_parsing_and_is_repaired, an_edited_package_info, edits_of_one_file, index_counts, named, two_files_that_declare_one_class};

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
