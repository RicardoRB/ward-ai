//! JSON printed the way the 0.12.x codec pretty-prints it: two-space indentation, `"key" : value`,
//! arrays and objects one element per line, `[ ]` and `{ }` when empty, and control characters as
//! upper-case `\u00XX` escapes.

use serde_json::Value;

/// `value` pretty-printed, without a trailing line break.
pub fn pretty(value: &Value) -> String {
    let mut out = String::new();
    write(value, 0, &mut out);
    out
}

fn write(value: &Value, depth: usize, out: &mut String) {
    match value {
        Value::Object(map) if map.is_empty() => out.push_str("{ }"),
        Value::Array(items) if items.is_empty() => out.push_str("[ ]"),
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                out.push_str(if index == 0 { "\n" } else { ",\n" });
                indent(depth + 1, out);
                string(key, out);
                out.push_str(" : ");
                write(item, depth + 1, out);
            }
            out.push('\n');
            indent(depth, out);
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                out.push_str(if index == 0 { "\n" } else { ",\n" });
                indent(depth + 1, out);
                write(item, depth + 1, out);
            }
            out.push('\n');
            indent(depth, out);
            out.push(']');
        }
        Value::String(text) => string(text, out),
        other => out.push_str(&other.to_string()),
    }
}

fn indent(depth: usize, out: &mut String) {
    out.push_str(&"  ".repeat(depth));
}

fn string(text: &str, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            control if u32::from(control) < 0x20 => out.push_str(&format!("\\u{:04X}", u32::from(control))),
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_like_the_java_codec() {
        let value: Value = serde_json::from_str(r#"{"x":{},"y":[],"n":1.0,"s":"a\u001fé/\t","a":[{"k":[1]}]}"#).unwrap();
        assert_eq!(
            pretty(&value),
            "{\n  \"x\" : { },\n  \"y\" : [ ],\n  \"n\" : 1.0,\n  \"s\" : \"a\\u001Fé/\\t\",\n  \"a\" : [\n    {\n      \"k\" : [\n        1\n      ]\n    }\n  ]\n}"
        );
    }
}
