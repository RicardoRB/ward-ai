//! The piece count of the languages of this crate (see `piece_checks`).

use crate::infrastructure::csharp::CSharpFrontend;
use crate::infrastructure::java::JavaFrontend;
use crate::infrastructure::kotlin::KotlinFrontend;
use crate::infrastructure::python::PythonFrontend;
use crate::infrastructure::rust::RustFrontend;
use crate::infrastructure::swift::SwiftFrontend;

#[path = "../../../ward-frontend-core/tests/support/piece_checks.rs"]
mod piece_checks;

use piece_checks::{Language, fill};
use ward_analysis_api::domain::port::NodeCount;
const LANGUAGES: [Language; 6] = [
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

#[test]
fn a_dense_file_of_any_shape_is_over_after_a_small_part_of_it_is_read() {
    piece_checks::a_dense_file_of_any_shape_is_over_after_a_small_part_of_it_is_read(&LANGUAGES);
}

#[test]
fn a_dense_file_that_needs_a_repair_in_every_statement_is_counted_by_pieces() {
    piece_checks::a_dense_file_that_needs_a_repair_in_every_statement_is_counted_by_pieces(&LANGUAGES);
}

#[test]
fn the_verdict_of_a_file_near_or_far_from_its_limit_is_that_of_the_whole_count() {
    piece_checks::the_verdict_of_a_file_near_or_far_from_its_limit_is_that_of_the_whole_count(&LANGUAGES);
}

#[test]
fn a_file_far_under_its_limit_is_within_it_with_nearly_the_whole_count() {
    piece_checks::a_file_far_under_its_limit_is_within_it_with_nearly_the_whole_count(&LANGUAGES);
}

#[test]
fn a_file_broken_near_its_start_or_end_gets_the_count_of_the_whole_file() {
    piece_checks::a_file_broken_near_its_start_or_end_gets_the_count_of_the_whole_file(&LANGUAGES);
}

#[test]
fn a_file_broken_after_its_limit_is_passed_is_over() {
    piece_checks::a_file_broken_after_its_limit_is_passed_is_over(&LANGUAGES);
}

#[test]
fn a_long_text_with_no_place_to_cut_it_is_counted_whole() {
    let text = format!("class A {{ String s = \"{}\"; }}", "x, y; ".repeat(20_000));
    let language = &LANGUAGES[0];
    let NodeCount::Within(all) = (language.measured)(&text, u64::MAX / 2).count else { panic!("over") };
    let measured = (language.measured)(&text, all);
    assert_eq!((measured.count, measured.read), (NodeCount::Within(all), 2 * text.len()));
}
