//! The piece count of TypeScript and JavaScript (see `piece_checks`).

use crate::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

#[path = "../../../ward-frontend-core/tests/support/piece_checks.rs"]
mod piece_checks;

use piece_checks::{Language, Shape};

const ECMA_SHAPES: [Shape; 4] = [
    ("", "f([1, 2]);\n", ""),
    ("const x = [\n", "{ a: 1, b: g(2) },\n", "];\n"),
    ("const x = 0\n", "+ a[1] * b\n", ";\n"),
    ("class A { m() { if (x) {\n", "const y = f(a) + g(b);\n", "} } }\n"),
];

const LANGUAGES: [Language; 2] = [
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
