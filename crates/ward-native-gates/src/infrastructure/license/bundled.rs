//! The SPDX list, the name and URL aliases, the classifiers and the license texts that ship inside
//! the binary (`resources/license`, the files of 0.12.x).

use crate::domain::license::{LicenseCatalog, LicenseTexts};
use std::collections::{BTreeSet, HashMap};

const SPDX_IDS: &str = include_str!("../../../resources/license/spdx-ids.txt");
const ALIASES: &str = include_str!("../../../resources/license/license-aliases.txt");
const CLASSIFIERS: &str = include_str!("../../../resources/license/classifiers.txt");

const TEXTS: [(&str, &str); 14] = [
    ("0BSD", include_str!("../../../resources/license/texts/0BSD.txt")),
    ("Apache-2.0", include_str!("../../../resources/license/texts/Apache-2.0.txt")),
    ("BSD-2-Clause", include_str!("../../../resources/license/texts/BSD-2-Clause.txt")),
    ("BSD-3-Clause", include_str!("../../../resources/license/texts/BSD-3-Clause.txt")),
    ("EPL-2.0", include_str!("../../../resources/license/texts/EPL-2.0.txt")),
    ("GPL-2.0", include_str!("../../../resources/license/texts/GPL-2.0.txt")),
    ("GPL-3.0", include_str!("../../../resources/license/texts/GPL-3.0.txt")),
    ("ISC", include_str!("../../../resources/license/texts/ISC.txt")),
    ("LGPL-2.1", include_str!("../../../resources/license/texts/LGPL-2.1.txt")),
    ("LGPL-3.0", include_str!("../../../resources/license/texts/LGPL-3.0.txt")),
    ("MIT", include_str!("../../../resources/license/texts/MIT.txt")),
    ("MPL-2.0", include_str!("../../../resources/license/texts/MPL-2.0.txt")),
    ("Unlicense", include_str!("../../../resources/license/texts/Unlicense.txt")),
    ("Zlib", include_str!("../../../resources/license/texts/Zlib.txt")),
];

pub struct BundledLicenseCatalog {
    ids: HashMap<String, String>,
    aliases: HashMap<String, String>,
    classifiers: HashMap<String, String>,
}

impl Default for BundledLicenseCatalog {
    fn default() -> BundledLicenseCatalog {
        BundledLicenseCatalog::new()
    }
}

impl BundledLicenseCatalog {
    pub fn new() -> BundledLicenseCatalog {
        BundledLicenseCatalog { ids: ids(SPDX_IDS), aliases: pairs(ALIASES), classifiers: pairs(CLASSIFIERS) }
    }

    /// Every SPDX id the list names, replacements of deprecated ids included.
    pub fn identifiers(&self) -> Vec<&str> {
        self.ids.values().map(String::as_str).collect()
    }

    pub fn alias_targets(&self) -> Vec<&str> {
        self.aliases.values().map(String::as_str).collect()
    }

    pub fn classifier_targets(&self) -> Vec<&str> {
        self.classifiers.values().map(String::as_str).collect()
    }
}

/// Lower case, no scheme or `www.`, runs of white space as one space, no trailing slash.
fn key(text: &str) -> String {
    let lower = text.trim().to_lowercase();
    let without_scheme = ["https://www.", "http://www.", "https://", "http://"].iter().find_map(|scheme| lower.strip_prefix(scheme)).unwrap_or(&lower);
    let mut plain = String::new();
    let mut in_space = false;
    for character in without_scheme.chars() {
        let space = matches!(character, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r');
        if !(space && in_space) {
            plain.push(if space { ' ' } else { character });
        }
        in_space = space;
    }
    plain.strip_suffix('/').map_or(plain.clone(), str::to_owned)
}

fn lines(content: &str) -> impl Iterator<Item = &str> {
    content.lines().filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
}

fn ids(content: &str) -> HashMap<String, String> {
    lines(content)
        .map(|line| match line.split_once('|') {
            Some((id, replacement)) => (id.to_lowercase(), replacement.to_owned()),
            None => (line.to_lowercase(), line.to_owned()),
        })
        .collect()
}

fn pairs(content: &str) -> HashMap<String, String> {
    lines(content)
        .filter_map(|line| line.rfind('=').filter(|at| *at > 0).map(|at| (key(&line[..at]), line[at + 1..].to_owned())))
        .collect()
}

impl LicenseCatalog for BundledLicenseCatalog {
    fn id(&self, id: &str) -> Option<String> {
        self.ids.get(&id.trim().to_lowercase()).cloned()
    }

    fn alias(&self, name_or_url: &str) -> Option<String> {
        self.aliases.get(&key(name_or_url)).cloned()
    }

    fn classifier(&self, classifier: &str) -> Option<String> {
        self.classifiers.get(&key(classifier)).cloned()
    }
}

#[derive(Default)]
pub struct BundledLicenseTexts;

impl LicenseTexts for BundledLicenseTexts {
    /// The text of `id`; `GPL-2.0-only` and `GPL-2.0-or-later` share the text of `GPL-2.0`.
    fn text(&self, id: &str) -> Option<String> {
        let file = if self.ids().contains(id) { id } else { family(id) };
        TEXTS.iter().find(|(name, _)| *name == file).map(|(_, text)| (*text).to_owned())
    }

    fn ids(&self) -> BTreeSet<String> {
        TEXTS.iter().map(|(name, _)| (*name).to_owned()).collect()
    }
}

fn family(id: &str) -> &str {
    id.strip_suffix("-only").or_else(|| id.strip_suffix("-or-later")).unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_of_an_alias_or_classifier_is_a_listed_spdx_id() {
        let catalog = BundledLicenseCatalog::new();
        let known: BTreeSet<String> = catalog.identifiers().iter().map(|id| id.to_lowercase()).collect();
        let strays: Vec<&str> =
            catalog.alias_targets().into_iter().chain(catalog.classifier_targets()).filter(|id| !known.contains(&id.to_lowercase())).collect();
        assert!(strays.is_empty(), "not SPDX ids: {strays:?}");
    }

    #[test]
    fn ids_aliases_and_urls_resolve_case_insensitively_and_deprecated_ids_get_their_replacement() {
        let catalog = BundledLicenseCatalog::new();
        assert_eq!(catalog.id(" apache-2.0 ").as_deref(), Some("Apache-2.0"));
        assert_eq!(catalog.id("GPL-2.0").as_deref(), Some("GPL-2.0-only"));
        assert_eq!(catalog.id("nothing"), None);
        assert_eq!(catalog.alias("HTTPS://www.Apache.org/licenses/LICENSE-2.0/").as_deref(), Some("Apache-2.0"));
        assert_eq!(catalog.alias("The   Apache\tSoftware License, Version 2.0").as_deref(), Some("Apache-2.0"));
        assert_eq!(catalog.classifier("Apache Software License").as_deref(), Some("Apache-2.0"));
    }

    #[test]
    fn texts_cover_the_family_of_a_versioned_id() {
        let texts = BundledLicenseTexts;
        assert!(texts.text("Apache-2.0").unwrap().contains("Apache License"));
        assert_eq!(texts.text("GPL-2.0-only"), texts.text("GPL-2.0"));
        assert_eq!(texts.text("GPL-3.0-or-later"), texts.text("GPL-3.0"));
        assert_eq!(texts.text("Nope-1.0"), None);
        assert_eq!(texts.ids().len(), 14);
    }
}
