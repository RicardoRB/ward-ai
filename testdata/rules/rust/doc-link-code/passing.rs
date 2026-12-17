/// Wraps a [`Vec<u8>`] and nothing else.
pub struct Bytes(Vec<u8>);

/// A space keeps the link and the code apart: [`Vec`] `<u8>`.
pub fn spaced() {}

/// A link whose text is words stays beside code: [the vector]`<u8>`.
pub fn words() {}

/// A link of code and words: [`Vec` of bytes]`x`.
pub fn mixed() {}

/// The code span never closes: [`Vec`]`x
pub fn open() {}

/// A break between the two: [`Vec`]
/// `<u8>`.
pub fn broken() {}

/// An escaped bracket is no link: \[`Vec`]`x`.
pub fn escaped() {}

/// Code that holds a link, quoted: ``[`Vec`]`x` `` and the rest.
pub fn quoted() {}

/// A fenced example:
///
/// ```
/// let s = "[`Vec`]`x`";
/// ```
pub fn fenced() {}

/// A link on its own line.
///
/// [`Vec`]
pub fn alone() {}
