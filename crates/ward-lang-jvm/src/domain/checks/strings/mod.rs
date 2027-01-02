//! Checks of strings, charsets, formats and regular expressions.
pub mod compared_charset;
pub mod computed_charset;
pub mod concatenation_in_append;
pub mod constant_variable;
pub mod format_constants;
pub mod format_string;
pub mod inverted_length_guard;
pub(crate) mod length_guards;
pub mod literal_argument;
pub mod locale_overload;
pub mod own_case_conversions;
pub mod string_buffer_capacity;
