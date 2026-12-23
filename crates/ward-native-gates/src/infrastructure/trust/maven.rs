//! Maven Central, for Maven and Gradle projects: an artifact exists when its `maven-metadata.xml`
//! does, and a version was published when its POM was uploaded.

use super::http::RegistryHttp;
use super::{asked, Releases};
use crate::domain::dependency::encode;
use std::collections::BTreeSet;

pub fn unsupported(name: &str) -> Option<&'static str> {
    name.split_once(':').is_none().then_some("it is not a group:artifact name")
}

pub fn releases(http: &RegistryHttp, base: &str, name: &str, versions: &BTreeSet<String>) -> Releases {
    let (group, artifact) = name.split_once(':').unwrap_or(("", name));
    let group: Vec<String> = group.split('.').map(encode).collect();
    let artifact = encode(artifact);
    let directory = format!("{base}/{}/{artifact}", group.join("/"));
    let dates = asked(versions, |version| {
        let version = encode(version);
        http.last_modified(&format!("{directory}/{version}/{artifact}-{version}.pom"))
    })?;
    // A POM with a date proves that the artifact exists, so only the others need a second request.
    let known = !dates.is_empty() || http.exists(&format!("{directory}/maven-metadata.xml"))?;
    Ok(known.then_some(dates))
}
