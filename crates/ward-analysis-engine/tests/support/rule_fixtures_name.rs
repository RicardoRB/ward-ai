//! The path a fixture is analysed under. A fixture test includes this file with `#[path]` at the
//! root of its crate, as `rule_fixtures_name`.

use std::fs;
use std::path::Path;

/// The path the rule sees: the first line of `filename-<fixture>.txt` or else of `filename.txt`
/// beside the fixture, if any, else the name of the fixture.
pub fn unit_name(file: &Path) -> String {
    let fixture = file.file_name().expect("name").to_string_lossy().into_owned();
    let stem = fixture.rsplit_once('.').map_or(fixture.as_str(), |(stem, _)| stem);
    let own = file.with_file_name(format!("filename-{stem}.txt"));
    let named = if own.is_file() { own } else { file.with_file_name("filename.txt") };
    fs::read_to_string(named).map_or(fixture, |text| text.trim().to_owned())
}
