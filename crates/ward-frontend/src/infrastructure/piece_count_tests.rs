//! Behaviour of the piece count in every language, told by its counts and by how much it read,
//! never by time or memory.

use ward_frontend_core::infrastructure::measure::Measured;
use crate::infrastructure::csharp::CSharpFrontend;
use crate::infrastructure::java::JavaFrontend;
use crate::infrastructure::kotlin::KotlinFrontend;
use crate::infrastructure::python::PythonFrontend;
use crate::infrastructure::rust::RustFrontend;
use crate::infrastructure::swift::SwiftFrontend;
use crate::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_analysis_api::domain::port::NodeCount;

/// The bytes of the dense files that must be over the limit of [`LOW`].
const DENSE: usize = 200_000;

/// A limit that each dense file passes early.
const LOW: u64 = 20_000;

/// Head, repeated body and tail of one file.
type Shape = (&'static str, &'static str, &'static str);

struct Language {
    name: &'static str,
    measured: fn(&str, u64) -> Measured,
    /// Flat statements, one huge declaration, one operator chain, statements nested in blocks.
    shapes: [Shape; 4],
    /// A form that the grammar reads only with a repair, in every statement.
    repaired: Option<Shape>,
    /// The bytes of a file that is compared with its whole count: enough for several pieces.
    compared: usize,
    broken: &'static str,
}

const ECMA_SHAPES: [Shape; 4] = [
    ("", "f([1, 2]);\n", ""),
    ("const x = [\n", "{ a: 1, b: g(2) },\n", "];\n"),
    ("const x = 0\n", "+ a[1] * b\n", ";\n"),
    ("class A { m() { if (x) {\n", "const y = f(a) + g(b);\n", "} } }\n"),
];

const LANGUAGES: [Language; 8] = [
    Language {
        name: "java",
        measured: JavaFrontend::measured,
        shapes: [
            ("class G { void m() {\n", "f(new int[] {1, 2});\n", "} }\n"),
            ("class G { Object x = l(", " g(1, a[2]),\n", "0); }\n"),
            ("class G { int x = 0\n", "+ a[1] * b\n", ";}\n"),
            ("class A { class B { void m() { if (x) {\n", "y = f(a) + g(b);\n", "} } } }\n"),
        ],
        repaired: Some(("class C { void m(Object o) {\n", "if (o instanceof J.Some(int n)) { use(n); }\n", "} }\n")),
        compared: 70_000,
        broken: "f(;;\n",
    },
    Language {
        name: "kotlin",
        measured: KotlinFrontend::measured,
        shapes: [
            ("", "val x = listOf(1, 2)\n", ""),
            ("val x = listOf(\n", "f(1, g(2)),\n", "0)\n"),
            ("val x = 0 +\n", "a[1] * b +\n", "0\n"),
            ("class A { fun m() { if (x) {\n", "val y = f(a) + g(b)\n", "} } }\n"),
        ],
        repaired: None,
        compared: 20_000,
        broken: "val = (\n",
    },
    Language {
        name: "python",
        measured: PythonFrontend::measured,
        shapes: [
            ("", "x=[1,2]\n", ""),
            ("x = [\n", "f(1, g(2)),\n", "0]\n"),
            ("x = (0\n", "+ a[1] * b\n", ")\n"),
            ("class A:\n    def m(self):\n        if x:\n", "            y = f(a) + g(b)\n", ""),
        ],
        repaired: Some(("", "class Box[T = int]:\n    pass\n", "")),
        compared: 70_000,
        broken: "def (:\n",
    },
    Language {
        name: "typescript",
        measured: |text, max| TypeScriptFrontend::measured(text, false, max),
        shapes: ECMA_SHAPES,
        repaired: Some(("", "if (n < never.length) { a(); }\n", "")),
        compared: 70_000,
        broken: "const = (;\n",
    },
    Language {
        name: "javascript",
        measured: JavaScriptFrontend::measured,
        shapes: ECMA_SHAPES,
        repaired: Some(("", "for (async of => {}; i < 10; ++i);\n", "")),
        compared: 70_000,
        broken: "const = (;\n",
    },
    Language {
        name: "csharp",
        measured: CSharpFrontend::measured,
        shapes: [
            ("class G { void M() {\n", "F(new int[] {1, 2});\n", "} }\n"),
            ("class G { object x = L(", "G(1, a[2]),\n", "0); }\n"),
            ("class G { int x = 0\n", "+ a[1] * b\n", ";}\n"),
            ("namespace N\n{\n class A\n {\n void M()\n {\n", "var y = F(a) + G(b);\n", "}\n}\n}\n"),
        ],
        repaired: Some(("class V { void M(int x) {\n", "{ var and = x; }\n", "} }\n")),
        compared: 70_000,
        broken: "F(;;\n",
    },
    Language {
        name: "rust",
        measured: RustFrontend::measured,
        shapes: [
            ("fn m() {\n", "f([1, 2]);\n", "}\n"),
            ("const X: &[A] = &[\n", "f(1, g(2)),\n", "];\n"),
            ("const X: i32 = 0\n", "+ a[1] * B\n", ";\n"),
            ("mod a { impl B { fn m() { if x {\n", "let y = f(a) + g(b);\n", "} } } }\n"),
        ],
        repaired: Some(("fn f(x: u8, y: u8) {\n", "loop { break (x).min(y); }\n", "}\n")),
        compared: 70_000,
        broken: "let = (;\n",
    },
    Language {
        name: "swift",
        measured: SwiftFrontend::measured,
        shapes: [
            ("", "let x = [1, 2]\n", ""),
            ("let x = [\n", "f(1, g(2)),\n", "0]\n"),
            ("let x = 0\n", "+ a[1] * b\n", ""),
            ("class A { func m() { if x {\n", "let y = f(a) + g(b)\n", "} } }\n"),
        ],
        repaired: None,
        compared: 20_000,
        broken: "let = (\n",
    },
];

/// A file of about `bytes` bytes.
fn fill((head, body, tail): Shape, bytes: usize) -> String {
    [head, &body.repeat(bytes / body.len()), tail].concat()
}

/// The count of the whole file: a limit just over the estimate of the pieces is too near to be
/// decided by them, so the count reads the whole file. How near is near grows with the pieces.
fn whole(language: &Language, text: &str) -> u64 {
    let NodeCount::Within(estimate) = (language.measured)(text, u64::MAX / 2).count else {
        panic!("{}: over every limit", language.name)
    };
    for margin in [16, 48, 80, 144, 272] {
        let measured = (language.measured)(text, estimate + margin);
        if let NodeCount::Within(nodes) = measured.count
            && measured.read > text.len() * 3 / 2
        {
            return nodes;
        }
    }
    panic!("{}: no limit near {estimate} reads the whole file", language.name)
}

fn assert_over_early(language: &Language, shape: Shape) {
    let text = fill(shape, DENSE);
    let measured = (language.measured)(&text, LOW);
    assert_eq!(measured.count, NodeCount::Over, "{} {}", language.name, shape.1);
    assert!(measured.read < text.len() / 2, "{} {} read {} of {}", language.name, shape.1, measured.read, text.len());
}

#[test]
fn a_dense_file_of_any_shape_is_over_after_a_small_part_of_it_is_read() {
    for language in &LANGUAGES {
        for shape in language.shapes {
            assert_over_early(language, shape);
        }
    }
}

#[test]
fn a_dense_file_that_needs_a_repair_in_every_statement_is_counted_by_pieces() {
    for language in &LANGUAGES {
        if let Some(shape) = language.repaired {
            assert_over_early(language, shape);
        }
    }
}

/// The verdict at `limit` is the one of the whole count, which is `all`.
fn assert_verdict(language: &Language, text: &str, all: u64, limit: u64, shape: Shape) {
    let count = (language.measured)(text, limit).count;
    assert_eq!(count == NodeCount::Over, all > limit, "{} {} limit {limit} of {all}: {count:?}", language.name, shape.1);
}

#[test]
fn the_verdict_of_a_file_near_or_far_from_its_limit_is_that_of_the_whole_count() {
    for language in &LANGUAGES {
        for shape in language.shapes {
            let text = fill(shape, language.compared);
            let all = whole(language, &text);
            for limit in [all / 2, all - 1, all, all + 1, all * 2] {
                assert_verdict(language, &text, all, limit, shape);
            }
            assert_eq!((language.measured)(&text, all).count, NodeCount::Within(all), "{} {}", language.name, shape.1);
        }
    }
}

#[test]
fn a_file_far_under_its_limit_is_within_it_with_nearly_the_whole_count() {
    for language in &LANGUAGES {
        for shape in language.shapes {
            let text = fill(shape, language.compared);
            let all = whole(language, &text);
            let measured = (language.measured)(&text, all * 2);
            let NodeCount::Within(nodes) = measured.count else { panic!("{} {}", language.name, shape.1) };
            let off = nodes.abs_diff(all);
            assert!(off <= all / 100, "{} {}: {nodes} of {all}", language.name, shape.1);
            assert!(measured.read <= text.len(), "{} {} read {}", language.name, shape.1, measured.read);
        }
    }
}

#[test]
fn a_file_broken_near_its_start_or_end_gets_the_count_of_the_whole_file() {
    for language in &LANGUAGES {
        let flat = language.shapes[0];
        let body = fill(flat, language.compared);
        let at_start = [language.broken, &body].concat();
        let at_end = [&body, language.broken].concat();
        for text in [at_start, at_end] {
            let measured = (language.measured)(&text, u64::MAX / 2);
            assert_eq!(measured.count, NodeCount::Within(1), "{}", language.name);
        }
    }
}

#[test]
fn a_file_broken_after_its_limit_is_passed_is_over() {
    for language in &LANGUAGES {
        let text = [&fill(language.shapes[0], DENSE), language.broken].concat();
        assert_eq!((language.measured)(&text, LOW).count, NodeCount::Over, "{}", language.name);
    }
}

#[test]
fn a_long_text_with_no_place_to_cut_it_is_counted_whole() {
    let text = format!("class A {{ String s = \"{}\"; }}", "x, y; ".repeat(20_000));
    let language = &LANGUAGES[0];
    let NodeCount::Within(all) = (language.measured)(&text, u64::MAX / 2).count else { panic!("over") };
    let measured = (language.measured)(&text, all);
    assert_eq!((measured.count, measured.read), (NodeCount::Within(all), 2 * text.len()));
}
