//! The text a stored [`FileEntry`] is kept as: the digest of its body on a line of its own, then the
//! body, which is the entry written field by field. A number is decimal and ends in `;`, a string
//! has its length before it, and a variant of an enum is a letter. Anything that does not decode
//! exactly is no entry.
mod read;
mod write;

use super::digest::sha256;
use super::entry::FileEntry;
use super::wire::NotAnEntry;

/// The text of `entry`.
pub(super) fn encode(entry: &FileEntry) -> String {
    let body = write::body(entry);
    format!("{}\n{body}", sha256(&body))
}

/// The entry in `text`; none when `text` is not exactly one.
pub(super) fn decode(text: &str) -> Option<FileEntry> {
    let (digest, body) = text.split_once('\n')?;
    if sha256(body) != digest {
        return None;
    }
    read::entry(body).map_err(|NotAnEntry| ()).ok()
}

#[cfg(test)]
mod tests;
