/// Wraps the `std::fs::File` of the input and a `read_buffer` for it.
pub struct Reader;

/// Returns the number of lines, like `len()` does.
pub fn count() {}

/// Words that are fine: GitHub, JavaScript, NASA, IDs, and the plain name Clippy.
pub fn words() {}

/// See <https://example.com/spec> and [the spec](https://example.com/spec) for the format.
pub fn spec() {}

/// ```
/// let read_buffer = std::fs::File::open("a");
/// ```
pub fn fenced() {}

/// > a quoted read_buffer is not text.
pub fn quoted() {}

/// Dashes in a snake_case-name are left alone.
pub fn dashed() {}

/// The escaped read\_buffer is not code either.
pub fn escaped() {}

/// A list:
///
/// - `read_buffer`
///
///     indented code is skipped
pub fn list() {}

/// Runs on NixOS with SQLite, PostgreSQL, WebRTC and OpenTelemetry under MinGW.
pub fn platforms() {}
