//! A small XML tree of the POM files: element names without prefix, trimmed text, no DOCTYPE.

use quick_xml::events::Event;
use quick_xml::Reader;

/// The base of a hexadecimal character reference such as `&#x41;`.
const HEX_RADIX: u32 = 16;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub text: String,
    /// The 1-based line where the start tag ends, as a StAX reader reports it.
    pub line: usize,
    pub children: Vec<Element>,
}

impl Element {
    /// The first child called `name`.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |child| child.name == name)
    }

    /// The trimmed text of the first child called `name`, or empty.
    pub fn child_text(&self, name: &str) -> &str {
        self.child(name).map_or("", |child| child.text.trim())
    }
}

/// Parses a document into its root element. A DOCTYPE, a mismatched tag or no root is an error,
/// as the secure parser of 0.12.x rejects them.
pub fn parse(content: &str) -> Result<Element, String> {
    let mut reader = Reader::from_str(content);
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut lines = Lines { content, seen: 0, line: 1 };
    loop {
        let event = reader.read_event().map_err(|error| error.to_string())?;
        let line = lines.at(usize::try_from(reader.buffer_position()).unwrap_or(content.len()));
        match event {
            Event::Start(start) => stack.push(open(&start, line)),
            Event::Empty(start) => close(open(&start, line), &mut stack, &mut root),
            Event::End(_) => {
                let element = stack.pop().ok_or("unbalanced end tag")?;
                close(element, &mut stack, &mut root);
            }
            Event::Text(text) => append(&mut stack, &text),
            Event::GeneralRef(reference) => append(&mut stack, &entity(&reference)),
            Event::CData(data) => append(&mut stack, &data),
            Event::DocType(_) => return Err("a DOCTYPE is not allowed".to_owned()),
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.is_empty() { root.ok_or_else(|| "no root element".to_owned()) } else { Err("unclosed element".to_owned()) }
}

fn open(start: &quick_xml::events::BytesStart<'_>, line: usize) -> Element {
    let full = start.name().as_ref().to_owned();
    let name = full.rsplit(':').next().unwrap_or(&full).to_owned();
    Element { name, line, ..Element::default() }
}

/// Counts the line breaks up to a byte position, moving forward only.
struct Lines<'a> {
    content: &'a str,
    seen: usize,
    line: usize,
}

impl Lines<'_> {
    fn at(&mut self, position: usize) -> usize {
        let end = position.min(self.content.len());
        if end > self.seen {
            self.line += self.content.as_bytes()[self.seen..end].iter().filter(|byte| **byte == b'\n').count();
            self.seen = end;
        }
        self.line
    }
}

fn close(element: Element, stack: &mut [Element], root: &mut Option<Element>) {
    match stack.last_mut() {
        Some(parent) => parent.children.push(element),
        None => *root = Some(element),
    }
}

fn append(stack: &mut [Element], text: &str) {
    if let Some(top) = stack.last_mut() {
        top.text.push_str(text);
    }
}

fn entity(name: &str) -> String {
    match name {
        "amp" => "&".to_owned(),
        "lt" => "<".to_owned(),
        "gt" => ">".to_owned(),
        "quot" => "\"".to_owned(),
        "apos" => "'".to_owned(),
        other => other
            .strip_prefix('#')
            .and_then(|digits| digits.strip_prefix('x').map_or_else(|| digits.parse().ok(), |hex| u32::from_str_radix(hex, HEX_RADIX).ok()))
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nested_elements_with_prefixes_entities_and_cdata() {
        let root = parse("<?xml version=\"1.0\"?><p:project xmlns:p=\"x\"><a>1 &amp; &#65;&#x42;</a><b><c/><![CDATA[<z>]]></b></p:project>").unwrap();
        assert_eq!((root.name.as_str(), root.child_text("a")), ("project", "1 & AB"));
        assert_eq!(root.child("b").map(|b| (b.children.len(), b.text.as_str())), Some((1, "<z>")));
    }

    #[test]
    fn an_element_knows_the_line_where_its_start_tag_ends() {
        let root = parse("<a>\n  <b>1</b>\n  <c\n   x=\"1\">2</c>\n  <d/>\n</a>").unwrap();
        let lines: Vec<usize> = root.children.iter().map(|child| child.line).collect();
        assert_eq!((root.line, lines), (1, vec![2, 4, 5]));
    }

    #[test]
    fn a_doctype_or_broken_markup_is_an_error() {
        assert!(parse("<!DOCTYPE x><x/>").is_err());
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("").is_err());
    }
}
