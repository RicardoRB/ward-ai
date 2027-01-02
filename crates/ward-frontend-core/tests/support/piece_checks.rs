//! What the piece count has to do in every language, told by its counts and by how much it read,
//! never by time or memory. Each frontend crate includes this file and gives it its languages.

use ward_analysis_api::domain::port::NodeCount;
use ward_frontend_core::infrastructure::measure::Measured;

/// The bytes of the dense files that must be over the limit of [`LOW`].
const DENSE: usize = 200_000;

/// A limit that each dense file passes early.
const LOW: u64 = 20_000;

/// Head, repeated body and tail of one file.
pub(super) type Shape = (&'static str, &'static str, &'static str);

pub(super) struct Language {
    pub(super) name: &'static str,
    pub(super) measured: fn(&str, u64) -> Measured,
    /// Flat statements, one huge declaration, one operator chain, statements nested in blocks.
    pub(super) shapes: [Shape; 4],
    /// A form that the grammar reads only with a repair, in every statement.
    pub(super) repaired: Option<Shape>,
    /// The bytes of a file that is compared with its whole count: enough for several pieces.
    pub(super) compared: usize,
    pub(super) broken: &'static str,
}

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

pub(super) fn a_dense_file_of_any_shape_is_over_after_a_small_part_of_it_is_read(languages: &[Language]) {
    for language in languages {
        for shape in language.shapes {
            assert_over_early(language, shape);
        }
    }
}

pub(super) fn a_dense_file_that_needs_a_repair_in_every_statement_is_counted_by_pieces(languages: &[Language]) {
    for language in languages {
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

pub(super) fn the_verdict_of_a_file_near_or_far_from_its_limit_is_that_of_the_whole_count(languages: &[Language]) {
    for language in languages {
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

pub(super) fn a_file_far_under_its_limit_is_within_it_with_nearly_the_whole_count(languages: &[Language]) {
    for language in languages {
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

pub(super) fn a_file_broken_near_its_start_or_end_gets_the_count_of_the_whole_file(languages: &[Language]) {
    for language in languages {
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

pub(super) fn a_file_broken_after_its_limit_is_passed_is_over(languages: &[Language]) {
    for language in languages {
        let text = [&fill(language.shapes[0], DENSE), language.broken].concat();
        assert_eq!((language.measured)(&text, LOW).count, NodeCount::Over, "{}", language.name);
    }
}
