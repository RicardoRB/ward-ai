//! Whether a namespace holds all of its file, so that the file-scoped form keeps what it means: a
//! file-scoped namespace takes every member of the file.

use std::ops::Range;

/// The starts of the statements that may stand outside the namespace: they name or import and
/// declare no member.
const OUTSIDE: [&str; 3] = ["using ", "global using ", "extern alias "];

/// Whether all of `text` outside `namespace` is comments, directives, imports and assembly
/// attributes, also in the branches that no parse reads.
pub(super) fn holds_the_file(text: &str, namespace: &Range<usize>) -> bool {
    let before = text.get(..namespace.start).unwrap_or_default();
    let after = text.get(namespace.end..).unwrap_or_default();
    [before, after].iter().all(|part| statements(part).is_some_and(|found| found.iter().all(|statement| declares_nothing(statement))))
}

/// An import, or nothing.
fn declares_nothing(statement: &str) -> bool {
    let statement = statement.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    statement.is_empty() || OUTSIDE.iter().any(|start| statement.starts_with(start)) && !declares_variable(statement)
}

/// Whether the statement is a `using` declaration or statement, such as `using var x = y`, which
/// has a type and a name before its `=`; an alias has one name.
fn declares_variable(statement: &str) -> bool {
    let words = |left: &str| left.split_whitespace().filter(|word| !matches!(*word, "global" | "using" | "static" | "unsafe")).count();
    statement.split_once('=').map_or_else(|| statement.contains('('), |(left, _)| words(left) > 1 || left.contains('('))
}

/// The statements of `part`, without comments, directives, and the attributes of the assembly and
/// of the module; none when it holds a block. A comment that the part cuts open takes the rest.
fn statements(part: &str) -> Option<Vec<String>> {
    let mut found = vec![String::new()];
    let mut rest = part.trim_start_matches('\u{feff}');
    let mut line_start = true;
    while let Some(next) = rest.chars().next() {
        let taken = if rest.starts_with("//") || line_start && next == '#' {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + "*/".len())
        } else if let Some(length) = assembly_attribute(rest) {
            length
        } else {
            match next {
                '{' | '}' => return None,
                ';' => found.push(String::new()),
                _ => found.last_mut()?.push(next),
            }
            next.len_utf8()
        };
        line_start = next == '\n' || line_start && next.is_whitespace();
        rest = rest.get(taken..).unwrap_or_default();
    }
    Some(found)
}

/// The length of the `[assembly: ...]` or `[module: ...]` that `text` starts with, whose strings
/// may hold brackets and comment marks.
fn assembly_attribute(text: &str) -> Option<usize> {
    let inside = text.strip_prefix('[')?.trim_start();
    let target = inside.strip_prefix("assembly").or_else(|| inside.strip_prefix("module"))?;
    if !target.trim_start().starts_with(':') {
        return None;
    }
    let (mut depth, mut quote, mut escaped) = (0_usize, None, false);
    for (at, c) in text.char_indices() {
        match (quote, c) {
            (Some(_), _) if escaped => escaped = false,
            (Some(_), '\\') => escaped = true,
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '[') => depth += 1,
            (None, ']') => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            (None, _) => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds(text: &str) -> bool {
        let start = text.find("namespace").expect("a namespace");
        let end = text.rfind('}').expect("its end") + 1;
        holds_the_file(text, &(start..end))
    }

    #[test]
    fn only_what_declares_no_member_may_stand_outside_the_namespace() {
        assert!(holds("// A { header }\n#nullable enable\nusing System;\nusing A = B.C;\n[assembly: X(1)]\n\nnamespace N\n{\n}\n/* tail */\n"));
        assert!(holds("#if NET\nnamespace N\n{\n}\n#endif\n"));
        assert!(holds("using P = (int A, int B);\n[assembly: X(\n    \"http://a]\",\n    1)]\nnamespace N\n{\n}\n"));
        assert!(!holds("using System; class A;\nnamespace N\n{\n}\n"));
        assert!(!holds("using (Open()) { }\nnamespace N\n{\n}\n"));
        for beside in ["class A;\n", "Run();\n", "using var x = y;\n", "using var x = Open();\n", "#if DEBUG\nenum E { A }\n#endif\n"] {
            assert!(!holds(&format!("{beside}namespace N\n{{\n}}\n")), "{beside}");
        }
    }
}
