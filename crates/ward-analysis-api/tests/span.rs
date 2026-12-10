//! `Span` rules and the conversion between code point offsets and byte offsets.

use ward_analysis_api::domain::ir::Span;

const TEXT: &str = "ab\n😀é = 1\nz";

#[test]
fn rejects_what_java_rejects() {
    assert!(Span::new(0, 1, 1, 1, 0, 0).is_err());
    assert!(Span::new(1, 1, 1, 0, 0, 0).is_err());
    assert!(Span::new(3, 1, 2, 1, 0, 0).is_err());
    assert!(Span::new(1, 5, 1, 4, 0, 3).is_err());
    assert!(Span::new(1, 1, 1, 3, 5, 4).is_err());
}

#[test]
fn keeps_positions_and_offsets() {
    let span = Span::new(2, 3, 2, 9, 10, 16).unwrap();
    assert_eq!(
        (span.start_line(), span.start_column(), span.end_line(), span.end_column()),
        (2, 3, 2, 9)
    );
    assert_eq!((span.start_offset(), span.end_offset()), (10, 16));
}

#[test]
fn columns_and_offsets_count_code_points_not_utf16_units() {
    // The emoji is one column and one offset (ANTLR's CodePointCharStream), 4 bytes and 2 UTF-16
    // units. `é` follows it, so it is the 2nd code point of line 2.
    let start = TEXT.find('é').unwrap();
    let span = Span::from_byte_range(TEXT, start..start + 'é'.len_utf8()).unwrap();
    assert_eq!((span.start_line(), span.start_column()), (2, 2));
    assert_eq!(span.start_offset(), TEXT[..start].chars().count());
    assert_eq!(span.start_offset(), 4);
    assert_eq!(TEXT.encode_utf16().count(), TEXT.chars().count() + 1);
}

#[test]
fn byte_ranges_round_trip_on_non_ascii_text() {
    let boundaries: Vec<usize> = TEXT.char_indices().map(|(at, _)| at).chain([TEXT.len()]).collect();
    for &start in &boundaries {
        for &end in boundaries.iter().filter(|&&end| end >= start) {
            let span = Span::from_byte_range(TEXT, start..end).unwrap();
            assert_eq!(span.byte_range(TEXT), Some(start..end), "{start}..{end}");
        }
    }
}

#[test]
fn end_position_is_that_of_the_last_code_point() {
    let whole = Span::from_byte_range(TEXT, 0..TEXT.len()).unwrap();
    assert_eq!((whole.end_line(), whole.end_column()), (3, 1));
    let empty = Span::from_byte_range(TEXT, 3..3).unwrap();
    assert_eq!((empty.start_line(), empty.start_column()), (2, 1));
    assert_eq!((empty.end_line(), empty.end_column()), (2, 1));
    assert_eq!(empty.start_offset(), empty.end_offset());
}

#[test]
fn rejects_ranges_that_are_not_code_point_ranges() {
    let emoji = TEXT.find('😀').unwrap();
    assert!(Span::from_byte_range(TEXT, emoji + 1..emoji + 4).is_err());
    let reversed = std::ops::Range { start: 4, end: 2 };
    assert!(Span::from_byte_range(TEXT, reversed).is_err());
    assert!(Span::from_byte_range(TEXT, 0..TEXT.len() + 1).is_err());
}

#[test]
fn a_span_after_the_text_has_no_byte_range() {
    let span = Span::new(1, 1, 1, 1, 0, 99).unwrap();
    assert_eq!(span.byte_range(TEXT), None);
    let late = Span::new(1, 1, 1, 1, 99, 99).unwrap();
    assert_eq!(late.byte_range(TEXT), None);
}
