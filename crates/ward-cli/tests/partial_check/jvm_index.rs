//! #1406: the sequences of `support/jvm_index_cases.rs` with a check after every edit, of the
//! edited files and of every file that has a finding.
use crate::edited_project::{Edit, Project};
use crate::jvm_index_cases::{RULES, Sequence, Step, a_class_added_and_removed, a_class_moved_between_files, a_file_that_stops_parsing_and_is_repaired, an_edited_package_info, edits_of_one_file, index_counts, named, two_files_that_declare_one_class};
use crate::project::{check, project, step};

/// The files the check after `edits` is asked about: those `present` that are edited or that have a
/// finding in some step.
fn asked<'a>(present: &[&'a str], edits: &[Edit], reported: &[&str]) -> Vec<&'a str> {
    let edited = |path: &str| edits.iter().any(|edit| matches!(edit, Edit::Write(to, _) | Edit::Prepend(to, _) | Edit::Rename(_, to) if *to == path));
    let has_finding = |path: &str| reported.iter().any(|finding| path.ends_with(&format!("/{}", finding.rsplit([' ', ':']).nth(1).expect("file"))));
    present.iter().filter(|path| edited(path) || has_finding(path)).copied().collect()
}

fn after_the_edit(warm: &Project, step_of: &Step, present: &[&str], reported: &[&str], what: &str) {
    let paths = asked(present, &step_of.edits, reported);
    let (partial, full) = step(warm, &step_of.edits, &paths, what);
    assert_eq!(named(&full.findings), step_of.found, "{what}: the findings");
    assert!(!partial.findings.is_empty(), "{what}: the check after the edit finds something");
    assert_eq!(index_counts(&partial.log, what), (step_of.parsed, present.len()), "{what}: the check after the edit parses");
    assert_eq!(index_counts(&full.log, what), (step_of.broken, present.len()), "{what}: the full check after it parses");
}

fn follow(sequences: Vec<Sequence>) {
    for sequence in sequences {
        let select = format!("preset = \"none\"\ninclude = [\"{RULES}\"]");
        let warm = project("**/*", &select, "", sequence.files);
        let mut present: Vec<&str> = sequence.files.iter().map(|(path, _)| *path).collect();
        let base = check(&warm, &[]);
        assert_eq!(named(&base.findings), sequence.found, "{}: before any edit", sequence.project);
        let reported: Vec<&str> = sequence.steps.iter().flat_map(|step| step.found).chain(sequence.found).copied().collect();
        for step_of in sequence.steps {
            let what = format!("{}, {}", sequence.project, step_of.name);
            // `step` applies the edits, so the paths after them are followed before it.
            Sequence::follow(&mut present, &step_of.edits);
            after_the_edit(&warm, &step_of, &present, &reported, &what);
        }
    }
}

#[test]
fn the_check_after_an_edit_of_one_jvm_file_parses_that_file_for_the_class_models() {
    follow(edits_of_one_file());
}

#[test]
fn the_check_after_adding_or_removing_a_jvm_class_parses_the_files_that_declare_with_its_name() {
    follow(a_class_added_and_removed());
}

#[test]
fn the_check_after_moving_a_jvm_class_reads_it_from_its_new_file() {
    follow(a_class_moved_between_files());
}

#[test]
fn the_check_after_an_edit_reads_the_winner_of_two_jvm_files_that_declare_one_class() {
    follow(two_files_that_declare_one_class());
}

#[test]
fn the_check_after_an_edit_of_a_package_info_parses_it_alone() {
    follow(an_edited_package_info());
}

#[test]
fn the_check_after_an_edit_parses_a_broken_jvm_file_in_every_run_until_it_is_repaired() {
    follow(a_file_that_stops_parsing_and_is_repaired());
}
