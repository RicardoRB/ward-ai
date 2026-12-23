//! PyPI: `<base>/pypi/<name>/json`, whose `releases` list the files of every version; a version was
//! published when its first file was uploaded.

use super::http::RegistryHttp;
use super::{dated, Releases};
use crate::domain::dependency::{encode, Ecosystem};
use crate::domain::vulnerability::for_ecosystem;
use crate::domain::vulnerability::instant::Instant;
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::BTreeSet;

pub fn releases(http: &RegistryHttp, base: &str, name: &str, versions: &BTreeSet<String>) -> Releases {
    let document = http.json(&format!("{base}/pypi/{}/json", encode(name)), None)?;
    Ok(document.map(|document| dated(versions, |version| first_upload(files(&document["releases"], version)?))))
}

/// The files of `version`, which a pin may write differently from PyPI (`1.0` is `1.0.0`).
fn files<'d>(releases: &'d Value, version: &str) -> Option<&'d Value> {
    let order = for_ecosystem(Ecosystem::PyPi);
    let same = |known: &str| order.comparable(known) && order.comparable(version) && order.compare(known, version) == Ok(Ordering::Equal);
    releases.get(version).or_else(|| releases.as_object()?.iter().find(|(known, _)| same(known)).map(|(_, files)| files))
}

fn first_upload(files: &Value) -> Option<Instant> {
    files.as_array()?.iter().filter_map(|file| Instant::parse(file["upload_time_iso_8601"].as_str()?)).min()
}
