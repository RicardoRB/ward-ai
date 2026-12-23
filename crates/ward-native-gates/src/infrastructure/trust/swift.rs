//! A SwiftPM package is a Git repository, so its source is the registry: a repository on
//! github.com exists when the GitHub API knows it, and a version was published when its tag was
//! made. The tag is the version, or the version after a `v`.

use super::http::RegistryHttp;
use super::{asked, Releases};
use crate::domain::dependency::encode;
use crate::domain::trust::RegistryUnavailable;
use crate::domain::vulnerability::instant::Instant;
use std::collections::BTreeSet;

const HOST: &str = "github.com/";

pub fn unsupported(name: &str) -> Option<&'static str> {
    let repository = name.strip_prefix(HOST).is_some_and(|path| path.split('/').count() == 2);
    (!repository).then_some("only repositories on github.com serve a tag date that Ward reads")
}

pub fn releases(http: &RegistryHttp, base: &str, token: Option<&str>, name: &str, versions: &BTreeSet<String>) -> Releases {
    let path: Vec<String> = name.strip_prefix(HOST).unwrap_or(name).split('/').map(encode).collect();
    let repository = format!("{base}/repos/{}", path.join("/"));
    let dates = asked(versions, |version| match tag_date(http, &repository, token, version)? {
        None => tag_date(http, &repository, token, &format!("v{version}")),
        found => Ok(found),
    })?;
    // A tag proves that the repository exists, which saves a request of the few GitHub allows.
    let known = !dates.is_empty() || http.json(&repository, token)?.is_some();
    Ok(known.then_some(dates))
}

/// The tagger date of an annotated tag, or the commit date of a lightweight one.
fn tag_date(http: &RegistryHttp, repository: &str, token: Option<&str>, tag: &str) -> Result<Option<Instant>, RegistryUnavailable> {
    let Some(reference) = http.json(&format!("{repository}/git/ref/tags/{}", encode(tag)), token)? else { return Ok(None) };
    let (route, who) = if reference["object"]["type"] == "tag" { ("tags", "tagger") } else { ("commits", "committer") };
    let Some(sha) = reference["object"]["sha"].as_str() else { return Ok(None) };
    let target = http.json(&format!("{repository}/git/{route}/{}", encode(sha)), token)?;
    Ok(target.and_then(|target| Instant::parse(target[who]["date"].as_str()?)))
}
