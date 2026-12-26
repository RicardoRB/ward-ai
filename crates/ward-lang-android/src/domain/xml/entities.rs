//! Resolves the five predefined entities and the numeric character references of XML text.
use super::XmlError;

/// `raw` with its references resolved; `offset` is where `raw` starts in the file.
pub fn decode(raw: &[char], offset: usize) -> Result<String, XmlError> {
    let mut out = String::with_capacity(raw.len());
    let mut index = 0;
    while index < raw.len() {
        let Some(amp) = raw[index..].iter().position(|c| *c == '&').map(|p| p + index) else {
            out.extend(&raw[index..]);
            break;
        };
        out.extend(&raw[index..amp]);
        let Some(semicolon) = raw[amp..].iter().position(|c| *c == ';').map(|p| p + amp) else {
            return Err(XmlError::new("unterminated reference", offset + amp));
        };
        let name: String = raw[amp + 1..semicolon].iter().collect();
        out.push(reference(&name, offset + amp)?);
        index = semicolon + 1;
    }
    Ok(out)
}

fn reference(name: &str, offset: usize) -> Result<char, XmlError> {
    match name {
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "amp" => Ok('&'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ if name.starts_with('#') => numeric(name, offset),
        _ => Err(XmlError::new(format!("unknown entity &{name};"), offset)),
    }
}

const HEX_RADIX: u32 = 16;
const DECIMAL_RADIX: u32 = 10;

fn numeric(name: &str, offset: usize) -> Result<char, XmlError> {
    let (digits, radix) = match name.strip_prefix("#x") {
        Some(hex) => (hex, HEX_RADIX),
        None => (&name[1..], DECIMAL_RADIX),
    };
    u32::from_str_radix(digits, radix)
        .ok()
        .and_then(char::from_u32)
        .ok_or_else(|| XmlError::new(format!("invalid character reference &{name};"), offset))
}
