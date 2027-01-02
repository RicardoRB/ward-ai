//! The edits the repairs are made of, each on the bytes of the parse text.

use ward_frontend_core::infrastructure::repair::Edit;
use std::ops::Range;

/// `new` written over the bytes it covers from `at`.
pub(super) fn write(at: usize, new: &str) -> Edit {
    Edit { range: at..at + new.len(), replacement: new.to_owned() }
}

/// `new` inserted before the byte `at`.
pub(super) fn insert(at: usize, new: &str) -> Edit {
    Edit { range: at..at, replacement: new.to_owned() }
}

/// The bytes of `range` of `text` overwritten by spaces, line breaks kept.
pub(super) fn blank(text: &str, range: Range<usize>) -> Edit {
    let spaces = text.as_bytes()[range.clone()]
        .iter()
        .map(|&b| if matches!(b, b'\n' | b'\r') { char::from(b) } else { ' ' })
        .collect();
    Edit { range, replacement: spaces }
}

/// The edits that turn the bytes of `range` of `text` into `new`, which is as long as they are;
/// none when they already are.
pub(super) fn change(text: &str, range: Range<usize>, new: &[u8]) -> Vec<Edit> {
    let old = &text.as_bytes()[range.clone()];
    let Some(first) = old.iter().zip(new).position(|(a, b)| a != b) else {
        return Vec::new();
    };
    let last = old.iter().zip(new).rposition(|(a, b)| a != b).unwrap_or(first);
    let replacement = String::from_utf8(new[first..=last].to_vec()).unwrap_or_default();
    let end = range.start + last + 1;
    vec![Edit { range: range.start + first..end, replacement }]
}
