//! The npm registry: `<base>/<name>`, whose `time` object dates every version.

use super::http::RegistryHttp;
use super::{dated, Releases};
use crate::domain::dependency::encode;
use crate::domain::vulnerability::instant::Instant;
use std::collections::BTreeSet;

pub fn releases(http: &RegistryHttp, base: &str, name: &str, versions: &BTreeSet<String>) -> Releases {
    let document = http.json(&format!("{base}/{}", encode(name)), None)?;
    Ok(document.map(|document| dated(versions, |version| Instant::parse(document["time"][version].as_str()?))))
}
