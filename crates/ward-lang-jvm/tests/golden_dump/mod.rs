//! The golden check of the dump tests: every source of a fixture folder gives its committed dump.
use std::fs;
use std::path::Path;

/// Renders each `source_ext` file of `testdata/<folder>` with `dump_of` and compares it with the
/// committed file of the same name with `golden_ext`.
pub fn every_fixture_gives_its_golden(
    folder: &str,
    source_ext: &str,
    golden_ext: &str,
    dump_of: impl Fn(&str) -> String,
) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(folder);
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(source_ext))
        .collect();
    names.sort();
    assert!(!names.is_empty());
    for name in names {
        let source = fs::read_to_string(folder.join(&name)).unwrap();
        let golden = fs::read_to_string(folder.join(name.replace(source_ext, golden_ext))).unwrap();
        assert_eq!(dump_of(&source), golden, "{name}");
    }
}
