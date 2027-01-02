//! The script of a Vue single-file component: the text of its `<script>` blocks where they stand
//! and nothing elsewhere, read with the HTML grammar, so the TypeScript and JavaScript frontends
//! and their rules see the component's code at its own lines and columns.

use tree_sitter::{Node, Parser};

/// What the rules read of a single-file component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptView {
    /// Whether a `<script>` block says `lang="ts"` or `lang="tsx"`.
    pub typescript: bool,
    /// The component text with everything outside the script blocks blanked: each character is
    /// a space, newlines stay, so every line and column of the script is where it was.
    pub text: String,
}

/// The script view of `source`, or none when the component has no `<script>` block or the text is
/// not read as HTML.
#[must_use]
pub fn script_view(source: &str) -> Option<ScriptView> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_html::LANGUAGE.into()).ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let blocks: Vec<Node> = root.children(&mut cursor).filter(|node| node.kind() == "script_element").collect();
    let ranges: Vec<(usize, usize)> = blocks
        .iter()
        .filter_map(|block| {
            let mut inner = block.walk();
            let body = block.children(&mut inner).find(|child| child.kind() == "raw_text")?;
            Some((body.start_byte(), body.end_byte()))
        })
        .collect();
    if ranges.is_empty() {
        return None;
    }
    let typescript = blocks.iter().any(|block| declares_typescript(*block, source));
    Some(ScriptView { typescript, text: blank_outside(source, &ranges) })
}

/// Whether the start tag of `block` has `lang="ts"` or `lang="tsx"`.
fn declares_typescript(block: Node, source: &str) -> bool {
    let mut cursor = block.walk();
    let Some(start) = block.children(&mut cursor).find(|child| child.kind() == "start_tag") else {
        return false;
    };
    let mut tag = start.walk();
    start
        .children(&mut tag)
        .filter(|child| child.kind() == "attribute")
        .any(|attribute| attribute_is(attribute, source, "lang", &["ts", "tsx"]))
}

/// Whether `attribute` is named `name` and its value, without quotes, is one of `values`.
fn attribute_is(attribute: Node, source: &str, name: &str, values: &[&str]) -> bool {
    let mut cursor = attribute.walk();
    let mut parts = attribute.children(&mut cursor);
    let named = parts.find(|part| part.kind() == "attribute_name").and_then(|part| source.get(part.byte_range()));
    let value = parts.find(|part| part.kind() == "quoted_attribute_value" || part.kind() == "attribute_value").and_then(|part| source.get(part.byte_range()));
    named.is_some_and(|found| found.eq_ignore_ascii_case(name)) && value.is_some_and(|text| values.contains(&text.trim_matches(['"', '\'']).to_ascii_lowercase().as_str()))
}

/// `source` with each character outside the byte `ranges` replaced by a space, newlines kept, and
/// the blanks at the end of a line cut so that a blanked line is empty, not trailing whitespace.
fn blank_outside(source: &str, ranges: &[(usize, usize)]) -> String {
    let mut out = String::with_capacity(source.len());
    let mut blanks = 0;
    for (at, c) in source.char_indices() {
        if c == '\n' || c == '\r' {
            out.truncate(out.len() - blanks);
            blanks = 0;
            out.push(c);
        } else if ranges.iter().any(|(start, end)| *start <= at && at < *end) {
            blanks = 0;
            out.push(c);
        } else {
            blanks += 1;
            out.push(' ');
        }
    }
    out.truncate(out.len() - blanks);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_stays_at_its_own_lines_and_the_template_is_blanked() {
        let source = "<template>\n  <p>{{ a }}</p>\n</template>\n<script setup lang=\"ts\">\nconst a = 1\n</script>\n<style>\n.x { color: red }\n</style>\n";
        let view = script_view(source).expect("view");
        assert!(view.typescript);
        assert_eq!(view.text.lines().count(), source.lines().count());
        assert_eq!(view.text.lines().nth(4), Some("const a = 1"));
        assert!(view.text.lines().take(4).all(str::is_empty));
        assert!(view.text.lines().skip(5).all(str::is_empty));
    }

    #[test]
    fn a_plain_script_is_javascript_and_two_blocks_are_kept() {
        let source = "<script>\nexport default { name: 'a' }\n</script>\n<script setup>\nconst b = 2\n</script>\n";
        let view = script_view(source).expect("view");
        assert!(!view.typescript);
        assert!(view.text.contains("export default") && view.text.contains("const b = 2"));
    }

    #[test]
    fn a_component_without_a_script_has_no_view() {
        assert_eq!(script_view("<template><p>hi</p></template>\n"), None);
    }

    #[test]
    fn a_script_word_in_a_comment_or_a_string_is_not_a_block() {
        let source = "<template><!-- <script>x</script> --></template>\n<script>\nconst s = '</p>'\n</script>\n";
        let view = script_view(source).expect("view");
        assert!(view.text.contains("const s = '</p>'"));
        assert!(!view.text.contains("x</script>"));
    }
}
