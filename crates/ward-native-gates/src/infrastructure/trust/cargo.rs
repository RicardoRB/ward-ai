//! crates.io: `<base>/api/v1/crates/<name>`, whose `versions` list gives each version's `created_at`.

use super::http::RegistryHttp;
use super::{dated, Releases};
use crate::domain::dependency::encode;
use crate::domain::vulnerability::instant::Instant;
use std::collections::BTreeSet;

pub fn releases(http: &RegistryHttp, base: &str, name: &str, versions: &BTreeSet<String>) -> Releases {
    let document = http.json(&format!("{base}/api/v1/crates/{}", encode(name)), None)?;
    Ok(document.map(|document| {
        dated(versions, |version| {
            let entry = document["versions"].as_array()?.iter().find(|entry| entry["num"] == version)?;
            Instant::parse(entry["created_at"].as_str()?)
        })
    }))
}
