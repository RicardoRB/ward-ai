//! Whether a URL text is one the WHATWG URL parser accepts.

const SPECIAL_SCHEMES: [&str; 5] = ["http", "https", "ws", "wss", "ftp"];
const REPLACED: [char; 11] = ['{', '}', '|', '\\', '^', '`', '"', ' ', '<', '>', '\t'];
const URI_PUNCTUATION: &str = "-_.!~*'()*;/?:@&=+$,#[]%";

/// Tells whether the text is an absolute URL, with a host for the special schemes.
///
/// shortcut: an absolute URI of RFC 2396 characters and a server-based authority with a host name
/// or IPv4 address, as `java.net.URI` reads it; upgrade when a URL that differs between that and
/// the WHATWG parser matters.
pub(super) fn valid(text: &str) -> bool {
    let cleaned: String = text
        .chars()
        .map(|character| if REPLACED.contains(&character) { "%20".to_owned() } else { character.to_string() })
        .collect();
    if !characters_valid(&cleaned) {
        return false;
    }
    let Some((scheme, rest)) = cleaned.split_once(':') else {
        return false;
    };
    if !scheme_valid(scheme) {
        return false;
    }
    !SPECIAL_SCHEMES.contains(&scheme) || host(rest).is_some_and(host_valid)
}

fn characters_valid(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.char_indices().all(|(index, character)| match character {
        '%' => escape(&bytes[index + 1..]),
        _ => character.is_ascii_alphanumeric() || URI_PUNCTUATION.contains(character) || !character.is_ascii() && !character.is_control(),
    })
}

fn escape(rest: &[u8]) -> bool {
    rest.len() >= 2 && rest[..2].iter().all(u8::is_ascii_hexdigit)
}

fn scheme_valid(scheme: &str) -> bool {
    scheme.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character))
}

/// The host of `//user@host:port/path`, or none when there is no authority.
fn host(rest: &str) -> Option<&str> {
    let authority = rest.strip_prefix("//")?;
    let end = authority.find(['/', '?', '#']).unwrap_or(authority.len());
    let server = authority[..end].rsplit('@').next()?;
    Some(server.rsplit_once(':').filter(|(_, port)| port.chars().all(|c| c.is_ascii_digit())).map_or(server, |(name, _)| name))
}

fn host_valid(host: &str) -> bool {
    if host.starts_with('[') {
        return host.ends_with(']');
    }
    let labels: Vec<&str> = host.split('.').collect();
    let labels = labels.strip_suffix(&[""]).unwrap_or(&labels);
    !labels.is_empty()
        && labels.iter().all(|label| {
            !label.is_empty()
                && label.starts_with(|c: char| c.is_ascii_alphanumeric())
                && label.ends_with(|c: char| c.is_ascii_alphanumeric())
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}
