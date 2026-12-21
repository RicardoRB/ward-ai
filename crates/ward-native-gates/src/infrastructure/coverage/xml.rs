//! Attribute reading shared by the XML coverage readers.

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::path::Path;

pub fn attribute(tag: &BytesStart<'_>, name: &str) -> Option<String> {
    tag.attributes().flatten().find(|found| found.key.local_name().as_ref() == name).and_then(|found| found.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|value| value.into_owned()))
}

/// A positive count: like `SafeXml.intAttribute` of 0.12.x, zero, negative and malformed values are absent.
pub fn number(tag: &BytesStart<'_>, name: &str) -> Option<u32> {
    attribute(tag, name)?.trim().parse().ok().filter(|value| *value > 0)
}

/// Hands every element of the XML report `text` to `visit`; `root` is the name its first element
/// must have, and `format` names the report kind in the refusal.
///
/// # Errors
/// Fails with a message that names the report when it is not XML or its root is not `root`.
pub fn visit_elements(report: &Path, text: &str, (root, format): (&str, &str), mut visit: impl FnMut(&BytesStart<'_>)) -> Result<(), String> {
    let shown = report.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let mut reader = Reader::from_str(text);
    let mut first = true;
    loop {
        match reader.read_event().map_err(|_| format!("{shown} is not a readable XML file"))? {
            Event::Start(tag) | Event::Empty(tag) => {
                let found = tag.local_name().as_ref().to_owned();
                if first && found != root {
                    return Err(format!("{shown} is not a {format} report: the root is {found}"));
                }
                first = false;
                visit(&tag);
            }
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}
