//! The analyzer ids that C# pragmas hide must be the counterpart ids of the rule catalog: every row
//! implemented in C# (`testdata/catalog/status/csharp/<file>.toml`) maps to exactly the ids its row
//! in `testdata/catalog/<file>.toml` lists for the .NET analyzers, the code-style rules and StyleCop.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use toml::{Table, Value};
use ward_lang_csharp::domain::suppression::analyzer_ids;

const TOOLS: [&str; 3] = ["dotnet-analyzers", "dotnet-code-style", "stylecop"];

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/catalog")
}

fn table(path: &Path) -> Table {
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    text.parse().unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}

#[test]
fn every_implemented_csharp_row_has_exactly_its_catalog_counterpart_ids() {
    let mut mapped = 0;
    let mut failures = Vec::new();
    let mut files: Vec<PathBuf> = fs::read_dir(catalog().join("status/csharp")).expect("status folder").map(|entry| entry.expect("entry").path()).collect();
    files.sort();
    for status in files {
        let file = status.file_name().expect("name").to_owned();
        let rows = table(&catalog().join(&file));
        for (name, value) in table(&status) {
            if value.as_str() != Some("implemented") {
                continue;
            }
            let row = rows
                .get("rule")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find(|row| row.get("name").and_then(Value::as_str) == Some(name.as_str()))
                .unwrap_or_else(|| panic!("{}: no row {name}", file.to_string_lossy()));
            let id = row.get("ids").and_then(|ids| ids.get("csharp")).and_then(Value::as_str).map_or_else(|| format!("ward:csharp/{name}"), str::to_owned);
            let expected: BTreeSet<String> = TOOLS.iter().flat_map(|tool| strings(row.get(*tool))).collect();
            let actual: BTreeSet<String> = analyzer_ids(&id).iter().map(|id| (*id).to_owned()).collect();
            if actual != expected {
                failures.push(format!("{id}: pragma ids {actual:?}, catalog {expected:?}"));
            }
            mapped += usize::from(!expected.is_empty());
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(mapped > 0);
}
