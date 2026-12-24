//! Valid Java and Kotlin the parsers rejected (#1377): each source parses, formats without a
//! change of its tokens and formats to itself a second time.

mod leaves;

use leaves::collect;
use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, FormatSyntax, SourceFormatter};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::java::{JavaFormatSyntax, JavaFormatter};
use ward_frontend::infrastructure::format::kotlin::{KotlinFormatSyntax, KotlinFormatter};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;

struct Language {
    language: AnalysisLanguage,
    path: &'static str,
    frontend: &'static dyn LanguageFrontend,
    formatter: &'static dyn SourceFormatter,
    syntax: &'static dyn FormatSyntax,
}

fn findings(of: &Language, text: &str) -> usize {
    let unit = SourceUnit::new(of.path, of.language, text).unwrap();
    of.frontend.parse(&unit).diagnostics.len()
}

fn check(of: &Language, sources: &[&str]) {
    let safety = FormatSafety::new(of.syntax);
    let options = FormatOptions::new(BTreeMap::new());
    for source in sources {
        assert_eq!(findings(of, source), 0, "syntax finding in:\n{source}");
        assert_no_token_is_lost(of, source);
        let formatted = match safety.format_safely(of.formatter, &options, source) {
            FormatResult::Formatted(text) => text,
            FormatResult::Unchanged => (*source).to_owned(),
            refused @ FormatResult::Refused { .. } => panic!("{refused:?} for:\n{source}"),
        };
        let words = |text: &str| text.split_whitespace().collect::<String>();
        assert_eq!(words(&formatted), words(source), "the formatter changed the code");
        let again = safety.format_safely(of.formatter, &options, &formatted);
        assert_eq!(again, FormatResult::Unchanged, "a second run of:\n{formatted}");
    }
}

const JAVA: Language = Language {
    language: AnalysisLanguage::Java,
    path: "m.java",
    frontend: &JavaFrontend,
    formatter: &JavaFormatter,
    syntax: &JavaFormatSyntax,
};

const KOTLIN: Language = Language {
    language: AnalysisLanguage::Kotlin,
    path: "m.kt",
    frontend: &KotlinFrontend,
    formatter: &KotlinFormatter,
    syntax: &KotlinFormatSyntax,
};

/// The tree holds every token of the source, in order: comments and white space aside, nothing is
/// lost.
fn assert_no_token_is_lost(of: &Language, source: &str) {
    let unit = SourceUnit::new(of.path, of.language, source).unwrap();
    let mut leaves = Vec::new();
    collect(&of.frontend.parse(&unit).tree, &mut leaves);
    leaves.retain(|leaf| !leaf.starts_with("//") && !leaf.starts_with("/*") && leaf != "<EOF>");
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .map(|line| line.replace("/* c */", ""))
        .collect();
    let words = |text: &str| text.split_whitespace().collect::<String>();
    assert_eq!(words(&leaves.concat()), words(&code), "tokens of:\n{source}");
}

fn java_method(body: &str) -> String {
    format!("class A {{\n    void m(Object o) {{\n        {body}\n    }}\n}}\n")
}

#[test]
fn java_record_patterns_may_have_a_qualified_type() {
    let sources: Vec<String> = [
        "if (o instanceof J1.Some(int number)) {\n            use(number);\n        }",
        "if (o instanceof a.b.Some(var number)) {\n            use(number);\n        }",
        "if (o instanceof J1.Empty()) {\n            use(o);\n        }",
        "if (o instanceof J1.Box<?>(var x) && x != null) {\n            use(x);\n        }",
        "if (o instanceof J1 . /* c */ Some(final int n)) {\n            use(n);\n        }",
        "if (o instanceof J1.Pair(J1.Some(var a), J1.Some(var b))) {\n            use(a);\n        }",
        "if (o instanceof Pair(Object z, Pair(_, J1.Deep.Some(var x)))) {\n            use(x);\n        }",
        "switch (o) {\n            case J1.Some(int number) -> use(number);\n            default -> use(0);\n        }",
        "switch (o) {\n            case J1.Some(var x) when x > a.b(1) -> use(x);\n            default -> use(0);\n        }",
        "switch (o) {\n            case J1.Some(var x):\n                use(x);\n                break;\n            default:\n                break;\n        }",
        "switch (o) {\n            case J1.Some(_), J1.Empty() -> use(0);\n            default -> use(1);\n        }",
        "switch (o) {\n            case J1.Empty(), J1.Gone() -> use(0);\n            default -> use(1);\n        }",
        "switch (o) {\n            case J1.Empty(), a.b.Pair(_, J1.Some(_)) when o != null -> use(0);\n            default -> use(1);\n        }",
        "switch (o) {\n            case J1.Empty(), J1.Gone():\n                break;\n            default:\n                break;\n        }",
        "int v = switch (o) {\n            case J1.Empty() -> 1;\n            case J1.Gone(), J1.Other() -> 2;\n            default -> 0;\n        };",
        "switch (o) {\n            case J1.Empty():\n                break;\n            default:\n                break;\n        }",
        "switch (o) {\n            case J1.Some _, J1.Box<?>(_) when o != null -> use(0);\n            default -> use(1);\n        }",
        "switch (o) {\n            case Pair(Outer.Some(var a), Outer.Some(var b)) -> a.use(b.of(x.y(1)));\n            default -> use(0);\n        }",
        "switch (o) {\n            case Pair(Outer.Some(var a), Object b) when check(x.y(1)) -> use(a);\n            default -> use(0);\n        }",
        "switch (o) {\n            case Pair(final int a, J1.Some(var b)) -> use(b);\n            default -> use(0);\n        }",
        "int v = switch (o) {\n            case J1.Some(var x) -> x;\n            default -> 0;\n        };",
        "boolean b = o instanceof J1.Some(int n) && n > a.b.size();",
        "// case a.b(x) and o instanceof a.B(var y)\n        String s = \"case a.b(x)\";\n        if (o instanceof J1.Some(var n)) {\n            use(n);\n        }",
    ]
    .iter()
    .map(|body| java_method(body))
    .collect();
    check(&JAVA, &sources.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn java_invalid_qualified_names_stay_syntax_errors() {
    for body in [
        "int a.b(1);",
        "if (o instanceof J1.Some(int)) {}",
        "if (o instanceof final J1.Some(int n)) {}",
        "if (o instanceof J1.Pair(final J1.Some(int n), var b)) {}",
        "boolean b = o instanceof J1.Some(1);",
    ] {
        assert_eq!(findings(&JAVA, &java_method(body)), 1, "{body}");
    }
}

#[test]
fn java_syntax_errors_after_a_qualified_pattern_keep_their_place() {
    let place = |pattern: &str| {
        let text = java_method(&format!("if (o instanceof {pattern}(var n)) {{}}\n        int = 1;"));
        let unit = SourceUnit::new(JAVA.path, JAVA.language, &text).unwrap();
        let found = JAVA.frontend.parse(&unit).diagnostics;
        (found[0].line(), found[0].column())
    };
    assert_eq!(place("a.b.Some"), place("abcdSome"));
    assert_eq!(place("a.b.Some").0, Some(4));
}

#[test]
fn kotlin_types_may_be_definitely_non_nullable() {
    check(
        &KOTLIN,
        &[
            "fun <T> solid(value: T & Any): Any = value\n",
            "class Box<T>(val kind: List<T & Any>)\n",
            "class Kept<T> : Base<T & Any>() {\n    val first: T & Any = take()\n}\n",
            "fun <T> cast(value: T): Any = value as T & Any\n",
            "fun <T> call(block: (T & Any) -> Unit, other: (T & Any)?) = block\n",
            "fun <T> (T & Any).extension() = toString()\n",
            "typealias Solid<T> = T & Any\n",
            "fun <T> typed() = listOf<T & Any>()\n",
            "fun <T> both(a: Boolean, b: Boolean) = a && b\n",
        ],
    );
    assert_eq!(findings(&KOTLIN, "val x: T & = 1\n"), 1);
    assert_eq!(findings(&KOTLIN, "val x = a & b\n"), 1);
}
