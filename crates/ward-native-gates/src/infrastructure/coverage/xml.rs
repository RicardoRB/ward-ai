//! Attribute reading shared by the XML coverage readers.

use quick_xml::events::BytesStart;

pub fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    tag.attributes().flatten().find(|found| found.key.local_name().as_ref() == name).and_then(|found| found.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|value| value.into_owned()))
}

/// A positive count: like `SafeXml.intAttribute` of 0.12.x, zero, negative and malformed values are absent.
pub fn number(tag: &BytesStart<'_>, name: &str) -> Option<u32> {
    attribute(tag, name)?.trim().parse().ok().filter(|value| *value > 0)
}
