//! The start tags of a project file with their attributes: what a `.csproj` says it includes. It
//! reads past comments, `CDATA` and declarations, and needs no more of XML than that.

use std::collections::BTreeMap;

/// A start tag.
pub struct Element {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
}

/// The start tags of `text`, in order.
pub fn elements(text: &str) -> Vec<Element> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        rest = if let Some(after) = rest.strip_prefix("!--") {
            skip_past(after, "-->")
        } else if let Some(after) = rest.strip_prefix("![CDATA[") {
            skip_past(after, "]]>")
        } else if rest.starts_with(['!', '?', '/']) {
            skip_past(rest, ">")
        } else {
            let (element, after) = element(rest);
            found.push(element);
            after
        };
    }
    found
}

fn skip_past<'a>(text: &'a str, end: &str) -> &'a str {
    text.find(end).map_or("", |at| &text[at + end.len()..])
}

/// The tag that starts `text`, after its `<`, and what follows it.
fn element(text: &str) -> (Element, &str) {
    let end = text.find(|c: char| c.is_whitespace() || c == '/' || c == '>').unwrap_or(text.len());
    let mut element = Element { name: text[..end].to_owned(), attributes: BTreeMap::new() };
    let mut rest = &text[end..];
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let Some(equals) = rest.find('=') else { break };
        if rest.find('>').is_some_and(|close| close < equals) {
            break;
        }
        let name = rest[..equals].trim().to_owned();
        let value = rest[equals + 1..].trim_start();
        let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
        let Some(length) = value[1..].find(quote) else { break };
        element.attributes.insert(name, unescaped(&value[1..=length]));
        rest = &value[length + 2..];
    }
    (element, skip_past(rest, ">"))
}

fn unescaped(value: &str) -> String {
    value.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tags_and_attributes_and_skips_comments() {
        let text = "<?xml version=\"1.0\"?>\n<Project Sdk='A.B'>\n<!-- <Import Project=\"x\"/> -->\n<ItemGroup><ProjectReference Include=\"..\\a\\a.csproj\" Condition=\"'$(X)' > '1'\"/></ItemGroup></Project>";
        let found = elements(text);
        let names: Vec<&str> = found.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Project", "ItemGroup", "ProjectReference"]);
        assert_eq!(found[0].attributes["Sdk"], "A.B");
        assert_eq!(found[2].attributes["Include"], "..\\a\\a.csproj");
    }
}
