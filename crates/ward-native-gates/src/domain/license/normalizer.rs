//! Turns what a package declares into a canonical SPDX expression, or nothing.

use super::{DeclaredEntry, DeclaredLicense, LicenseCatalog, LicenseExpression, parse_expression};

const ONLY: &str = "-only";
const OR_LATER: &str = "-or-later";

/// `(DocumentRef-[A-Za-z0-9.-]+:)?LicenseRef-[A-Za-z0-9.-]+`
fn is_license_ref(written: &str) -> bool {
    let word = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    let local = match written.split_once(':') {
        Some((document, rest)) if document.strip_prefix("DocumentRef-").is_some_and(word) => rest,
        Some(_) => return false,
        None => written,
    };
    local.strip_prefix("LicenseRef-").is_some_and(word)
}

pub struct LicenseNormalizer<'a> {
    catalog: &'a dyn LicenseCatalog,
}

impl<'a> LicenseNormalizer<'a> {
    pub fn new(catalog: &'a dyn LicenseCatalog) -> LicenseNormalizer<'a> {
        LicenseNormalizer { catalog }
    }

    /// Several entries are alternatives: they join with OR; one unknown entry makes all unknown.
    pub fn normalize(&self, declared: &DeclaredLicense) -> Option<LicenseExpression> {
        let entries: Option<Vec<LicenseExpression>> = declared.entries.iter().map(|entry| self.entry(entry)).collect();
        entries?.into_iter().reduce(|left, right| LicenseExpression::Or(Box::new(left), Box::new(right)))
    }

    fn entry(&self, entry: &DeclaredEntry) -> Option<LicenseExpression> {
        if let Some(id) = Some(&entry.url).filter(|url| !url.is_empty()).and_then(|url| self.catalog.alias(url)) {
            return Some(LicenseExpression::term(&id));
        }
        if entry.name.is_empty() {
            return None;
        }
        parse_expression(&entry.name)
            .and_then(|parsed| self.canonical(&parsed))
            .or_else(|| self.catalog.alias(&entry.name).map(|id| LicenseExpression::term(&id)))
    }

    fn canonical(&self, expression: &LicenseExpression) -> Option<LicenseExpression> {
        match expression {
            LicenseExpression::Term { id, exception } => self.canonical_term(id, exception.as_deref()),
            LicenseExpression::And(left, right) => {
                Some(LicenseExpression::And(Box::new(self.canonical(left)?), Box::new(self.canonical(right)?)))
            }
            LicenseExpression::Or(left, right) => {
                Some(LicenseExpression::Or(Box::new(self.canonical(left)?), Box::new(self.canonical(right)?)))
            }
        }
    }

    fn canonical_term(&self, written: &str, exception: Option<&str>) -> Option<LicenseExpression> {
        let id = self.identifier(written)?;
        match exception {
            None => Some(LicenseExpression::term(&id)),
            Some(exception) => {
                self.catalog.id(exception).map(|exception| LicenseExpression::Term { id, exception: Some(exception) })
            }
        }
    }

    /// `GPL-2.0+` is `GPL-2.0-or-later` (only the deprecated `-only` family has a `+`).
    fn identifier(&self, written: &str) -> Option<String> {
        if is_license_ref(written) {
            return Some(written.to_owned());
        }
        let Some(base) = written.strip_suffix('+') else { return self.catalog.id(written) };
        self.catalog.id(base).and_then(|id| id.strip_suffix(ONLY).map(|stem| format!("{stem}{OR_LATER}")))
    }
}
