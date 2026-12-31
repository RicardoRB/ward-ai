//! The pnpm catalog entries of a `pnpm-workspace.yaml`: the `catalog:` section, which names the
//! default catalog, and the named sections under `catalogs:`. The reader is line based and reads
//! only the two-level shape pnpm documents; any other line is ignored.

/// The name of the catalog that the `catalog:` section declares.
pub const DEFAULT: &str = "default";

const CATALOG: &str = "catalog";
const CATALOGS: &str = "catalogs";
const OVERRIDES: &str = "overrides";
/// The text of a version that names a catalog entry, before the catalog name.
pub const REFERENCE: &str = "catalog:";
const COLON: char = ':';
const COMMENT: &str = " #";

/// One dependency that a catalog pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// The catalog name, [`DEFAULT`] for the `catalog:` section.
    pub catalog: String,
    /// The dependency name, without quotes.
    pub dependency: String,
    /// The version range as written, without quotes.
    pub version: String,
    /// The 1-based line where the dependency is written.
    pub line: usize,
    /// The 1-based column where the dependency name starts.
    pub column: usize,
}

/// The catalog entries of `text`, in file order.
#[must_use]
pub fn parse(text: &str) -> Vec<CatalogEntry> {
    let mut reader = Reader::default();
    for (i, line) in text.split('\n').enumerate() {
        reader.line(line, i + 1);
    }
    reader.entries
}

/// The `(catalog, dependency)` pairs that the versions of the `overrides:` section name.
#[must_use]
pub fn override_references(text: &str) -> Vec<(String, String)> {
    let mut section = false;
    let mut found = Vec::new();
    for line in text.split('\n').map(strip_comment) {
        let content = line.trim();
        if content.is_empty() {
        } else if line.trim_start().len() == line.len() {
            section = content.strip_suffix(COLON) == Some(OVERRIDES);
        } else if section && let Some((key, version)) = content.split_once(": ") {
            found.extend(reference(unquote(key.trim()), unquote(version.trim())));
        }
    }
    found
}

/// The `(catalog, dependency)` that an override of `selector` to `version` names, when it names one.
/// The dependency is the last of a `parent>child` selector, without the version it selects.
#[must_use]
pub fn reference(selector: &str, version: &str) -> Option<(String, String)> {
    let name = version.strip_prefix(REFERENCE)?;
    let catalog = if name.is_empty() { DEFAULT } else { name };
    let last = selector.rsplit('>').next().unwrap_or(selector);
    let dependency = last.rsplit_once('@').filter(|(kept, _)| !kept.is_empty()).map_or(last, |(kept, _)| kept);
    Some((catalog.to_owned(), dependency.to_owned()))
}

/// The state of the reader: the section it is in, and the named catalog under `catalogs`.
#[derive(Default)]
struct Reader {
    entries: Vec<CatalogEntry>,
    top: &'static str,
    named: String,
    child_indent: Option<usize>,
}

impl Reader {
    fn line(&mut self, raw_line: &str, line: usize) {
        let raw = strip_comment(raw_line);
        if raw.trim().is_empty() {
            return;
        }
        let indent = raw.len() - raw.trim_start().len();
        let content = raw.trim();
        if indent == 0 {
            self.top = header(content);
            self.named.clear();
            self.child_indent = None;
        } else if self.top == CATALOG {
            add_entry(&mut self.entries, DEFAULT, content, line, indent);
        } else if self.top == CATALOGS {
            self.named_line(content, line, indent);
        }
    }

    fn named_line(&mut self, content: &str, line: usize, indent: usize) {
        let child = *self.child_indent.get_or_insert(indent);
        if indent == child && content.ends_with(COLON) {
            self.named = unquote(&content[..content.len() - 1]).to_owned();
        } else if indent > child && !self.named.is_empty() {
            let named = self.named.clone();
            add_entry(&mut self.entries, &named, content, line, indent);
        }
    }
}

/// The section a top-level line opens: `catalog`, `catalogs`, or none.
fn header(content: &str) -> &'static str {
    match content.strip_suffix(COLON) {
        Some(CATALOG) => CATALOG,
        Some(CATALOGS) => CATALOGS,
        _ => "",
    }
}

fn add_entry(
    entries: &mut Vec<CatalogEntry>,
    catalog: &str,
    content: &str,
    line: usize,
    indent: usize,
) {
    let Some(colon) = content.find(COLON).filter(|colon| *colon > 0) else {
        return;
    };
    let name = unquote(content[..colon].trim());
    let version = unquote(content[colon + 1..].trim());
    if !name.is_empty() && !version.is_empty() {
        entries.push(CatalogEntry {
            catalog: catalog.to_owned(),
            dependency: name.to_owned(),
            version: version.to_owned(),
            line,
            column: indent + 1,
        });
    }
}

fn strip_comment(line: &str) -> &str {
    if line.trim_start().starts_with('#') {
        return "";
    }
    line.find(COMMENT).map_or(line, |at| &line[..at])
}

fn unquote(text: &str) -> &str {
    let quoted = text.len() >= 2
        && (text.starts_with('"') || text.starts_with('\''))
        && text.as_bytes()[text.len() - 1] == text.as_bytes()[0];
    if quoted {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_default_and_the_named_catalogs() {
        let text = "packages:\n  - 'a'\ncatalog:\n  react: ^18 # pinned\n  \"vue\": '3'\n# note\ncatalogs:\n  legacy:\n    react: ^16\n  next:\n    'lit': 3\nother:\n  x: 1\n";
        let found: Vec<_> = parse(text)
            .into_iter()
            .map(|e| (e.catalog, e.dependency, e.version, e.line, e.column))
            .collect();
        let entry =
            |c: &str, d: &str, v: &str, l, col| (c.to_owned(), d.to_owned(), v.to_owned(), l, col);
        assert_eq!(
            found,
            [
                entry("default", "react", "^18", 4, 3),
                entry("default", "vue", "3", 5, 3),
                entry("legacy", "react", "^16", 9, 5),
                entry("next", "lit", "3", 11, 5),
            ]
        );
    }
}
