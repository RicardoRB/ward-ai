//! nuget.org: an id exists when the flat container lists it, and a version is dated by the
//! `published` field of its registration leaf. Addresses are lower case, without build metadata.

use super::http::RegistryHttp;
use super::{asked, Releases};
use crate::domain::dependency::encode;
use crate::domain::vulnerability::instant::Instant;
use std::collections::BTreeSet;

pub fn releases(http: &RegistryHttp, base: &str, name: &str, versions: &BTreeSet<String>) -> Releases {
    let id = encode(&name.to_lowercase());
    if !http.exists(&format!("{base}/v3-flatcontainer/{id}/index.json"))? {
        return Ok(None);
    }
    let dates = asked(versions, |version| {
        let plain = version.split('+').next().unwrap_or(version).to_lowercase();
        let leaf = http.json(&format!("{base}/v3/registration5-gz-semver2/{id}/{}.json", encode(&plain)), None)?;
        // nuget.org dates an unlisted version in 1900, which is not when it was published.
        Ok(leaf.and_then(|leaf| Instant::parse(leaf["published"].as_str()?)).filter(|date| *date > Instant::EPOCH))
    })?;
    Ok(Some(dates))
}
