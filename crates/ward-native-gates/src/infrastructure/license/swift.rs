//! A Swift package's license from the license file of its checkout, because `Package.swift`
//! declares none: `LICENSE`, `LICENSE.md`, `LICENSE.txt` or `COPYING` in `.build/checkouts/<name>`
//! or `SourcePackages/checkouts/<name>` under the member directory or the project root. The text is
//! matched against the bundled license texts; a text that matches none is unrecognized.

use crate::domain::dependency::Dependency;
use crate::domain::license::{DeclaredLicense, LicenseLookup, LicenseMetadata, LicenseTexts, Reason};
use crate::domain::project::Project;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::fs;
use std::path::{Path, PathBuf};

const FILES: [&str; 4] = ["LICENSE", "LICENSE.md", "LICENSE.txt", "COPYING"];
const CHECKOUTS: [&str; 2] = [".build/checkouts", "SourcePackages/checkouts"];
const HEADER_LENGTH: usize = 400;
const TITLE_LENGTH: usize = 60;
/// Short texts differ in a clause, so only long standard texts are recognized by their header.
const MIN_HEADER_TEXT: usize = 3000;

pub struct SwiftLicenseMetadata {
    texts: Box<dyn LicenseTexts>,
}

impl SwiftLicenseMetadata {
    pub fn new(texts: Box<dyn LicenseTexts>) -> SwiftLicenseMetadata {
        SwiftLicenseMetadata { texts }
    }

    fn read(&self, path: &Path, file: &str) -> LicenseLookup {
        let Ok(text) = fs::read_to_string(path) else {
            return LicenseLookup::missing(Reason::Unrecognized, &format!("{file} is unreadable"));
        };
        match self.matching(&text) {
            Some(id) => LicenseLookup::found(DeclaredLicense::of(&id), "license-file"),
            None => LicenseLookup::missing(Reason::Unrecognized, &format!("the text of {file} matches no bundled license")),
        }
    }

    /// The id of the bundled text that `candidate` is: equal after normalization, or beginning with
    /// the standard header of a long text. A near match is never accepted, since a changed clause
    /// must not pass for a permissive license.
    fn matching(&self, candidate: &str) -> Option<String> {
        let normalized = normalize(candidate);
        if normalized.is_empty() {
            return None;
        }
        let bundled: Vec<(String, String)> = self.texts.ids().into_iter().map(|id| (self.texts.text(&id).map(|text| normalize(&text)).unwrap_or_default(), id)).collect();
        let exact = bundled.iter().find(|(text, _)| *text == normalized);
        let header = || bundled.iter().find(|(text, _)| starts_with_header(&normalized, text));
        exact.or_else(header).map(|(_, id)| id.clone())
    }
}

impl LicenseMetadata for SwiftLicenseMetadata {
    fn lookup(&self, project: &Project, module_path: &str, dependency: &Dependency) -> LicenseLookup {
        let name = &dependency.id.name;
        let repository = name.rsplit('/').next().unwrap_or(name);
        let Some(checkout) = checkout(&project.root, module_path, repository) else {
            return LicenseLookup::missing(Reason::NotInstalled, &format!("{repository} has no local checkout"));
        };
        match FILES.iter().find(|file| checkout.join(file).is_file()) {
            Some(file) => self.read(&checkout.join(file), file),
            None => LicenseLookup::missing(Reason::NoLicenseDeclared, "the checkout has no license file"),
        }
    }
}

fn checkout(root: &Path, module_path: &str, repository: &str) -> Option<PathBuf> {
    [root.join(module_path), root.to_path_buf()].iter().flat_map(|base| CHECKOUTS.iter().map(move |checkouts| base.join(checkouts))).find_map(|directory| named(&directory, repository))
}

/// The checkout directory called `repository`, ignoring case.
fn named(directory: &Path, repository: &str) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(directory)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && path.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase() == repository.to_lowercase()))
        .collect();
    found.sort();
    found.into_iter().next()
}

fn starts_with_header(candidate: &str, bundled: &str) -> bool {
    bundled.chars().count() >= MIN_HEADER_TEXT && candidate.starts_with(&bundled.chars().take(HEADER_LENGTH).collect::<String>())
}

/// Lower case, one space, no copyright lines, no years, no short title line.
fn normalize(text: &str) -> String {
    let mut kept = String::new();
    let mut first = true;
    for line in text.lines() {
        let lower = line.trim().to_lowercase();
        if lower.is_empty() || lower.starts_with("copyright") || lower.starts_with("(c)") {
            continue;
        }
        let title = first && lower.chars().count() < TITLE_LENGTH && !lower.ends_with('.');
        first = false;
        if !title {
            kept.push_str(&lower);
            kept.push(' ');
        }
    }
    let years = StdBuiltin::new(r"\b(19|20)\d{2}(\s*[-,]\s*(19|20)\d{2})*\b");
    let spaces = StdBuiltin::new(r"\s+");
    spaces.replace_all(&years.replace_all(&kept, ""), " ").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem};
    use crate::domain::project::BuildTool;
    use crate::domain::test_support::dependency;
    use crate::infrastructure::license::BundledLicenseTexts;

    const MIT: &str = "MIT License\n\nCopyright (c) 2020 Someone\n\nPermission is hereby granted, free of charge, to any person obtaining a copy";

    struct Texts;
    impl LicenseTexts for Texts {
        fn text(&self, id: &str) -> Option<String> {
            (id == "MIT").then(|| "MIT License\n\nCopyright (c) <year> <holders>\n\nPermission is hereby granted, free of charge, to any person obtaining a copy".to_owned())
        }
        fn ids(&self) -> std::collections::BTreeSet<String> {
            ["MIT".to_owned()].into()
        }
    }

    #[test]
    fn matches_texts_after_normalization_and_rejects_a_changed_text() {
        let reader = SwiftLicenseMetadata::new(Box::new(Texts));
        assert_eq!(reader.matching(MIT).as_deref(), Some("MIT"));
        assert_eq!(reader.matching(&MIT.replace("free of charge", "for a fee")), None);
        assert_eq!(reader.matching("  "), None);
    }

    #[test]
    fn reads_the_checkout_license_file_of_a_package() {
        let root = std::env::temp_dir().join(format!("ward-swift-license-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        for (name, file) in [("Alpha", Some(MIT)), ("beta", Some("unknown text")), ("gamma", None)] {
            let dir = root.join(".build/checkouts").join(name);
            fs::create_dir_all(&dir).unwrap();
            if let Some(text) = file {
                fs::write(dir.join("LICENSE"), text).unwrap();
            }
        }
        let reader = SwiftLicenseMetadata::new(Box::new(Texts));
        let project = Project::new(root.clone(), BuildTool::SwiftPm, false);
        let look = |url: &str| reader.lookup(&project, "", &dependency(Ecosystem::SwiftUrl, url, "1.0.0", DependencyScope::Runtime, true));
        assert_eq!(look("github.com/x/alpha").license.unwrap().describe(), "MIT");
        assert_eq!(look("github.com/x/beta").reason, Some(Reason::Unrecognized));
        assert_eq!(look("github.com/x/gamma").reason, Some(Reason::NoLicenseDeclared));
        assert_eq!(look("github.com/x/delta").reason, Some(Reason::NotInstalled));
        fs::remove_dir_all(&root).expect("cleanup");
        assert!(BundledLicenseTexts.ids().len() > 3);
    }
}
