//! The rules about the `info` object: contact, description and license.
use super::{OpenApiFinding, fields, findings};
use crate::domain::document::OpenApiDocument;
use super::Row;

/// The rules of this module, by name.
pub(super) const RULES: &[Row] = &[
    ("contact-properties", contact_properties),
    ("info-contact", contact),
    ("info-description", description),
    ("info-license", license),
    ("license-url", license_url),
];

const INFO: &str = "info";
const CONTACT: &str = "contact";
const LICENSE: &str = "license";

/// `info-contact`: `info.contact` is present.
pub(super) fn contact(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    fields::require_truthy(
        document,
        document.root(),
        "Info object must have \"contact\" object.",
        &[INFO, CONTACT],
    )
}

/// `contact-properties`: a `contact` has a name, a url and an email.
pub(super) fn contact_properties(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    let message = "Contact object must have \"name\", \"url\" and \"email\".";
    let Some(contact) = fields::at(document, document.root(), &[INFO, CONTACT]) else {
        return Vec::new();
    };
    findings::distinct(
        ["name", "url", "email"]
            .iter()
            .flat_map(|property| fields::require_truthy(document, contact, message, &[property]))
            .collect(),
    )
}

/// `info-description`: `info.description` is a non-empty string.
pub(super) fn description(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    fields::require_truthy(
        document,
        document.root(),
        "Info \"description\" must be present and non-empty string.",
        &[INFO, "description"],
    )
}

/// `info-license`: `info.license` is present.
pub(super) fn license(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    fields::require_truthy(
        document,
        document.root(),
        "Info object must have \"license\" object.",
        &[INFO, LICENSE],
    )
}

/// `license-url`: `info.license.url` is present.
pub(super) fn license_url(document: &OpenApiDocument) -> Vec<OpenApiFinding> {
    fields::require_truthy(
        document,
        document.root(),
        "License object must include \"url\".",
        &[INFO, LICENSE, "url"],
    )
}
