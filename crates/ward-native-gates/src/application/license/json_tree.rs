//! The pretty JSON writer of the SBOM: two-space indent, `{}` and `[]` for empty values, a final
//! newline, keys in insertion order. `serde_json` cannot match its escapes byte for byte.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Object(Vec<(String, Json)>),
    Array(Vec<Json>),
    Number(i64),
    Text(String),
}

impl Json {
    pub fn text(value: &str) -> Json {
        Json::Text(value.to_owned())
    }

    pub fn object(entries: Vec<(&str, Json)>) -> Json {
        Json::Object(entries.into_iter().map(|(key, value)| (key.to_owned(), value)).collect())
    }

    pub fn write(&self) -> String {
        let mut out = String::new();
        self.append(&mut out, 0);
        out.push('\n');
        out
    }

    fn append(&self, out: &mut String, depth: usize) {
        match self {
            Json::Object(entries) => object(out, entries, depth),
            Json::Array(items) => array(out, items, depth),
            Json::Number(number) => out.push_str(&number.to_string()),
            Json::Text(text) => quote(out, text),
        }
    }
}

fn object(out: &mut String, entries: &[(String, Json)], depth: usize) {
    if entries.is_empty() {
        out.push_str("{}");
        return;
    }
    out.push_str("{\n");
    for (index, (key, value)) in entries.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&"  ".repeat(depth + 1));
        quote(out, key);
        out.push_str(": ");
        value.append(out, depth + 1);
    }
    out.push('\n');
    out.push_str(&"  ".repeat(depth));
    out.push('}');
}

fn array(out: &mut String, items: &[Json], depth: usize) {
    if items.is_empty() {
        out.push_str("[]");
        return;
    }
    out.push_str("[\n");
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str(&"  ".repeat(depth + 1));
        item.append(out, depth + 1);
    }
    out.push('\n');
    out.push_str(&"  ".repeat(depth));
    out.push(']');
}

fn quote(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", control as u32)),
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_nested_values_with_two_space_indent_and_empty_containers() {
        let tree = Json::object(vec![
            ("a", Json::Number(1)),
            ("b", Json::Array(vec![])),
            ("c", Json::object(vec![])),
            ("d", Json::Array(vec![Json::text("x\"\\\n\r\t\u{1}é")])),
        ]);
        let expected = "{\n  \"a\": 1,\n  \"b\": [],\n  \"c\": {},\n  \"d\": [\n    \"x\\\"\\\\\\n\\r\\t\\u0001é\"\n  ]\n}\n";
        assert_eq!(tree.write(), expected);
    }
}
