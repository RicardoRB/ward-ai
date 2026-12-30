//! Whether a namespace holds all of its file, so that the file-scoped form keeps what it means: a
//! file-scoped namespace takes every member of the file.

use std::ops::Range;

/// The lines that may stand outside the namespace, by how they start: they name or import and
/// declare no member.
const OUTSIDE: [&str; 5] = ["#", "using ", "global using ", "extern alias ", ";"];

/// Whether all of `text` outside `namespace` is comments, directives, imports and assembly
/// attributes, also in the branches that no parse reads.
pub(super) fn holds_the_file(text: &str, namespace: &Range<usize>) -> bool {
    let before = text.get(..namespace.start).unwrap_or_default();
    let after = text.get(namespace.end..).unwrap_or_default();
    [before, after].iter().all(|part| uncommented(part).lines().all(declares_nothing))
}

fn declares_nothing(line: &str) -> bool {
    let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let attribute = line.starts_with("[assembly:") && line.ends_with(']') || line.starts_with("[module:") && line.ends_with(']');
    line.is_empty() || attribute || OUTSIDE.iter().any(|start| line.starts_with(start)) && !line.contains(['(', '{']) && !declares_variable(line)
}

/// Whether the line is a `using` declaration such as `using var x = y;`, which has a type and a
/// name before its `=`; an alias has one name.
fn declares_variable(line: &str) -> bool {
    let words = |left: &str| left.split_whitespace().filter(|word| !matches!(*word, "global" | "using" | "static" | "unsafe")).count();
    line.split_once('=').is_some_and(|(left, _)| words(left) > 1)
}

/// `text` without its comments, its line breaks kept; a comment that the part of a file cuts open
/// takes the rest.
fn uncommented(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("//").into_iter().chain(rest.find("/*")).min() {
        let (code, comment) = rest.split_at(at);
        kept.push_str(code);
        let end = if comment.starts_with("//") { comment.find('\n') } else { comment.find("*/").map(|end| end + "*/".len()) };
        rest = end.and_then(|end| comment.get(end..)).unwrap_or_default();
    }
    kept.push_str(rest);
    kept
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
        for beside in ["class A;\n", "Run();\n", "using var x = y;\n", "using var x = Open();\n", "#if DEBUG\nenum E { A }\n#endif\n"] {
            assert!(!holds(&format!("{beside}namespace N\n{{\n}}\n")), "{beside}");
        }
    }
}
