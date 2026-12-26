//! Outbound adapters of the `dependency-trust` gate: the public registry of each ecosystem.

mod cargo;
mod dotnet;
mod http;
mod manifests;
mod maven;
mod node;
mod python;
mod swift;

pub use manifests::FileManifestTexts;

use crate::domain::dependency::Ecosystem;
use crate::domain::trust::{PackageRegistries, RegistryUnavailable};
use crate::domain::vulnerability::instant::Instant;
use http::RegistryHttp;
use std::collections::{BTreeMap, BTreeSet};

/// The publication date of each version asked about; `None` when the name is not known.
type Releases = Result<Option<BTreeMap<String, Instant>>, RegistryUnavailable>;

/// The address of each registry.
struct Addresses {
    maven: String,
    npm: String,
    pypi: String,
    github: String,
    crates: String,
    nuget: String,
}

pub struct HttpPackageRegistries {
    http: RegistryHttp,
    addresses: Addresses,
    /// `GITHUB_TOKEN`, sent to the GitHub API only and never logged.
    github_token: Option<String>,
}

impl HttpPackageRegistries {
    /// The public registries, read over HTTPS only.
    pub fn public(ward_version: &str) -> HttpPackageRegistries {
        let addresses = Addresses {
            maven: "https://repo1.maven.org/maven2".to_owned(),
            npm: "https://registry.npmjs.org".to_owned(),
            pypi: "https://pypi.org".to_owned(),
            github: "https://api.github.com".to_owned(),
            crates: "https://crates.io".to_owned(),
            nuget: "https://api.nuget.org".to_owned(),
        };
        let github_token = std::env::var("GITHUB_TOKEN").ok().filter(|token| !token.trim().is_empty());
        HttpPackageRegistries { http: RegistryHttp::new(ward_version, true), addresses, github_token }
    }
}

impl PackageRegistries for HttpPackageRegistries {
    fn unsupported(&self, ecosystem: Ecosystem, name: &str) -> Option<&'static str> {
        match ecosystem {
            Ecosystem::Maven => maven::unsupported(name),
            Ecosystem::SwiftUrl => swift::unsupported(name),
            Ecosystem::Npm | Ecosystem::PyPi | Ecosystem::CratesIo | Ecosystem::NuGet => None,
        }
    }

    fn releases(&self, ecosystem: Ecosystem, name: &str, versions: &BTreeSet<String>) -> Releases {
        let (http, at) = (&self.http, &self.addresses);
        match ecosystem {
            Ecosystem::Maven => maven::releases(http, &at.maven, name, versions),
            Ecosystem::Npm => node::releases(http, &at.npm, name, versions),
            Ecosystem::PyPi => python::releases(http, &at.pypi, name, versions),
            Ecosystem::SwiftUrl => swift::releases(http, &at.github, self.github_token.as_deref(), name, versions),
            Ecosystem::CratesIo => cargo::releases(http, &at.crates, name, versions),
            Ecosystem::NuGet => dotnet::releases(http, &at.nuget, name, versions),
        }
    }
}

/// The versions `date` gives a publication date for.
fn dated(versions: &BTreeSet<String>, date: impl Fn(&str) -> Option<Instant>) -> BTreeMap<String, Instant> {
    versions.iter().filter_map(|version| Some((version.clone(), date(version)?))).collect()
}

/// As `dated`, when a date needs a request of its own.
fn asked(versions: &BTreeSet<String>, date: impl Fn(&str) -> Result<Option<Instant>, RegistryUnavailable>) -> Result<BTreeMap<String, Instant>, RegistryUnavailable> {
    let mut dates = BTreeMap::new();
    for version in versions {
        if let Some(published) = date(version)? {
            dates.insert(version.clone(), published);
        }
    }
    Ok(dates)
}

#[cfg(test)]
mod tests;
