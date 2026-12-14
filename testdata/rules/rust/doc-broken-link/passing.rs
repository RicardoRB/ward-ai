/// Reads the settings, as described in [the guide](https://example.com/guide/settings)
/// of the project.
pub fn settings() {}

/// A link written as a reference [the notes][notes] keeps its target in one line.
///
/// [notes]: https://example.com/notes
pub fn notes() {}

/// Code is not a link: `[the notes](notes/`
/// and the next line.
pub fn code() {}

/// ```
/// let link = "[a](b";
/// let more = 1;
/// ```
pub fn fenced() {}
