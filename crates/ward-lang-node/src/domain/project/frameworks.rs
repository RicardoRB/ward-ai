//! The frameworks whose conventional entry files Ward does not model. A workspace that depends on
//! one is silent for unused files, since its pages, routes or components are entries by
//! convention. Each row names the knip plugin that would model it, so the row can be removed when
//! that plugin is ported.

use super::manifests::{Manifest, SECTIONS};

/// Package names whose workspace is silent for unused files, with the knip plugin they need.
const PACKAGES: [(&str, &str); 8] = [
    ("next", "knip next plugin: pages, app routes and middleware"),
    ("nuxt", "knip nuxt plugin: pages, layouts and server routes"),
    ("astro", "knip astro plugin: pages and content collections"),
    ("@sveltejs/kit", "knip sveltekit plugin: routes and hooks"),
    (
        "@angular/core",
        "knip angular plugin: modules, components and routes",
    ),
    ("gatsby", "knip gatsby plugin: pages and gatsby-* files"),
    (
        "@nestjs/core",
        "knip nestjs plugin: modules and controllers",
    ),
    (
        "vite",
        "knip vite plugin: index.html entries and the config file",
    ),
];

/// Package name prefixes whose workspace is silent, with the same meaning as [`PACKAGES`].
const PREFIXES: [(&str, &str); 1] = [("@remix-run/", "knip remix plugin: routes and root files")];

/// Whether the manifest depends on a framework listed in this table.
#[must_use]
pub fn is_framework_workspace(owner: &Manifest) -> bool {
    SECTIONS
        .iter()
        .flat_map(|section| owner.manifest.entries(section))
        .any(|dependency| framework(&dependency.key).is_some())
}

/// The knip plugin a package needs, when it is a framework of the table.
fn framework(name: &str) -> Option<&'static str> {
    PACKAGES
        .iter()
        .find(|(package, _)| *package == name)
        .or_else(|| PREFIXES.iter().find(|(prefix, _)| name.starts_with(prefix)))
        .map(|(_, plugin)| *plugin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_framework_package_or_prefix_is_named() {
        assert!(framework("next").is_some());
        assert!(framework("@remix-run/node").is_some());
        assert!(framework("react").is_none());
    }
}
