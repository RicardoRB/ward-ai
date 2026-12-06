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

fn numeric(name: &str, offset: usize) -> Result<char, XmlError> {
    let hex = name.starts_with("#x");
    let digits = &name[if hex { 2 } else { 1 }..];
    u32::from_str_radix(digits, if hex { 16 } else { 10 })
        .ok()
        .and_then(char::from_u32)
        .ok_or_else(|| XmlError::new(format!("invalid character reference &{name};"), offset))
}
