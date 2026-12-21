//! The text rules of `$ref` values: where they point and how a pointer is followed.
use super::{DocNode, Kind};

/// The most digits of an array index in a JSON pointer.
const MAX_INDEX_DIGITS: usize = 9;

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

/// The characters of a percent escape: `%` and two hexadecimal digits.
const PERCENT_ESCAPE_LENGTH: usize = 3;

const SUPPORTED: [&str; 2] = ["3.0", "3.1"];

/// Why a reference value can never be used, or none when it may be tried.
pub(super) fn problem(reference: &str) -> Option<String> {
    let lower = reference.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(format!(
            "the reference '{reference}' is remote; Ward does not fetch remote references"
        ));
    }
    let colon = reference.find(':');
    let hash = reference.find('#');
    match (colon, hash) {
        (Some(colon), Some(hash)) if colon > hash => None,
        (Some(_), _) => Some(format!(
            "the reference '{reference}' uses an unsupported scheme"
        )),
        _ => None,
    }
}

/// The project path of the file part of a reference made in `from`: relative to the directory of
/// `from`, normalized; none when it leaves the project root.
pub(super) fn path(from: &str, file_part: &str) -> Option<String> {
    if file_part.is_empty() {
        return Some(from.to_owned());
    }
    if file_part.starts_with('/') {
        return None;
    }
    let directory = from.rfind('/').map_or("", |slash| &from[..slash]);
    normalize(&format!("{directory}/{file_part}"))
}

fn normalize(joined: &str) -> Option<String> {
    let mut segments: Vec<&str> = Vec::new();
    for segment in joined.split('/') {
        if segment == ".." {
            segments.pop()?;
        } else if !segment.is_empty() && segment != "." {
            segments.push(segment);
        }
    }
    if segments.is_empty() {
        None
    } else {
        Some(segments.join("/"))
    }
}

/// Follows a JSON pointer (`/a/b/0`, empty for the root) from `root`.
pub(super) fn pointer<'a>(root: &'a DocNode, pointer: &str) -> Option<&'a DocNode> {
    if pointer.is_empty() || pointer == "/" {
        return Some(root);
    }
    let rest = pointer.strip_prefix('/')?;
    let mut current = root;
    for raw in rest.split('/') {
        let token = raw.replace("~1", "/").replace("~0", "~");
        current = step(current, &token)?;
    }
    Some(current)
}

fn step<'a>(node: &'a DocNode, token: &str) -> Option<&'a DocNode> {
    match node.kind {
        Kind::Object => node.get(token),
        Kind::Array => {
            let index = array_index(token)?;
            node.at(index)
        }
        _ => None,
    }
}

/// `0|[1-9][0-9]{0,8}`.
fn array_index(token: &str) -> Option<usize> {
    let digits = token.bytes().all(|byte| byte.is_ascii_digit());
    let plain = token == "0" || !token.starts_with('0');
    if digits && plain && !token.is_empty() && token.len() <= MAX_INDEX_DIGITS {
        token.parse().ok()
    } else {
        None
    }
}

/// Whether an `openapi` version text is 3.0 or 3.1, with or without a patch.
pub(super) fn supported_version(version: &str) -> bool {
    SUPPORTED
        .iter()
        .any(|major| *major == version || version.starts_with(&format!("{major}.")))
}

/// The `$ref` objects of a file, in file order.
pub(super) fn references_in(root: &DocNode) -> Vec<DocNode> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.reference().is_some() {
            found.push(node.clone());
        }
        stack.extend(node.children().into_iter().rev());
    }
    found
}

/// Decodes the percent escapes of a file part or fragment (a `+` stays a plus).
pub(super) fn decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |at: usize| {
            bytes
                .get(at)
                .and_then(|byte| char::from(*byte).to_digit(HEX_RADIX))
        };
        if bytes[index] == b'%'
            && let (Some(high), Some(low)) = (hex(index + 1), hex(index + 2))
        {
            out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
            index += PERCENT_ESCAPE_LENGTH;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod array_index_tests {
    use super::array_index;

    #[test]
    fn an_array_index_is_zero_or_digits_without_a_leading_zero_up_to_nine() {
        assert_eq!(["0", "7", "120", "123456789"].map(array_index), [Some(0), Some(7), Some(120), Some(123_456_789)]);
        assert_eq!(["", "01", "-1", "1a", "1234567890"].map(array_index), [None; 5]);
    }
}
