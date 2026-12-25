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

/// Files of the Next app router, by name without extension.
const NEXT_APP: [&str; 15] = [
    "page", "layout", "route", "loading", "error", "global-error", "not-found", "template", "default", "sitemap",
    "robots", "manifest", "icon", "opengraph-image", "twitter-image",
];

/// Whether a framework reads the exports of a file by name, from its top folder below `src` (none at
/// the root), its other folders and its name without extension.
type Reads = fn(Option<&str>, &[&str], &str) -> bool;

/// The convention files of each framework; a name that ends in `/` is a package scope.
const CONVENTIONS: [(&str, Reads); 6] = [
    ("next", next_file),
    ("@sveltejs/kit", svelte_kit_file),
    ("@remix-run/", remix_file),
    ("@react-router/", remix_file),
    ("astro", |top, _, stem| top == Some("pages") || (top.is_none() && stem == "middleware")),
    ("gatsby", |top, _, stem| top == Some("pages") || (top.is_none() && stem.starts_with("gatsby-"))),
];

fn next_file(top: Option<&str>, _: &[&str], stem: &str) -> bool {
    match top {
        None => ["middleware", "proxy", "instrumentation", "instrumentation-client"].contains(&stem),
        Some("app") => NEXT_APP.contains(&stem),
        Some(folder) => folder == "pages",
    }
}

fn svelte_kit_file(top: Option<&str>, _: &[&str], stem: &str) -> bool {
    stem.starts_with('+') || top == Some("params") || (top.is_none() && ["hooks", "hooks.server", "hooks.client"].contains(&stem))
}

fn remix_file(top: Option<&str>, folders: &[&str], stem: &str) -> bool {
    top == Some("app") && (folders.contains(&"routes") || ["root", "entry.client", "entry.server"].contains(&stem))
}

/// Whether the framework of the package reads the exports of `path` by name, such as `metadata` of
/// a Next layout or `load` of a SvelteKit page: no file of the project imports them.
#[must_use]
pub fn is_convention_file(owner: &Manifest, path: &str) -> bool {
    let inside = path.strip_prefix(owner.directory.as_str()).unwrap_or(path).trim_start_matches('/');
    let mut folders: Vec<&str> = inside.split('/').collect();
    let name = folders.pop().unwrap_or_default();
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let top = folders.iter().copied().find(|folder| *folder != "src");
    CONVENTIONS.iter().any(|(package, reads)| reads(top, &folders, stem) && declares(owner, package))
}

fn declares(owner: &Manifest, package: &str) -> bool {
    SECTIONS
        .iter()
        .flat_map(|section| owner.manifest.entries(section))
        .any(|entry| entry.key == package || (package.ends_with('/') && entry.key.starts_with(package)))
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
    fn a_framework_reads_the_exports_of_its_convention_files_only() {
        use crate::domain::project::manifests::by_directory;
        use ward_analysis_engine::domain::rule::ProjectFiles;
        let reads = |package: &str, path: &str| {
            let text = format!("{{\"dependencies\": {{\"{package}\": \"1\"}}}}");
            let files = ProjectFiles::new(std::iter::once(("web/package.json".to_owned(), text)).collect());
            is_convention_file(&by_directory(&files)["web"], &format!("web/{path}"))
        };
        for path in ["app/layout.tsx", "src/app/blog/page.tsx", "app/api/x/route.ts", "pages/index.tsx", "middleware.ts"] {
            assert!(reads("next", path), "{path}");
            assert!(!reads("react", path), "{path}");
        }
        assert!(!reads("next", "app/format.ts") && !reads("next", "lib/page.ts") && !reads("next", "lib/middleware.ts"));
        assert!(reads("@sveltejs/kit", "src/routes/+page.ts") && reads("@sveltejs/kit", "src/hooks.server.ts"));
        assert!(!reads("@sveltejs/kit", "src/lib/format.ts"));
        assert!(reads("@remix-run/node", "app/routes/home.tsx") && !reads("@remix-run/node", "app/format.ts"));
        assert!(reads("astro", "src/pages/feed.ts") && reads("gatsby", "gatsby-node.js"));
    }

    #[test]
    fn a_framework_package_or_prefix_is_named() {
        assert!(framework("next").is_some());
        assert!(framework("@remix-run/node").is_some());
        assert!(framework("react").is_none());
    }
}
