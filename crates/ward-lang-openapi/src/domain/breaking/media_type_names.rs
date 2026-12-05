//! Reads a media type name such as `application/json;charset=utf-8`.

/// The name among `kept` that is the plain form of a structured-syntax `name`: for
/// `application/problem+json` it is `application/json`.
#[must_use]
pub fn generalized_to(name: &str, kept: &[String]) -> Option<String> {
    let essence = essence(name);
    let plus = essence.find('+')?;
    let slash = essence.find('/')?;
    let general = format!("{}{}", &essence[..=slash], &essence[plus + 1..]);
    kept.iter().find(|entry| self::essence(entry) == general).cloned()
}

/// The lower-case type without parameters.
#[must_use]
pub fn essence(name: &str) -> String {
    name.split(';').next().unwrap_or("").trim().to_lowercase()
}

/// Whether a parameter of `before` changed its value (`changed`), or is gone, in `after`.
#[must_use]
pub fn differs(before: &str, after: &str, changed: bool) -> bool {
    let kept = parameters(after);
    parameters(before).iter().any(|(name, value)| {
        let now = kept.iter().find(|(other, _)| other == name);
        if changed {
            now.is_some_and(|(_, other)| other != value)
        } else {
            now.is_none()
        }
    })
}

/// The parameters of a media type name, by lower-case name; a later one wins over an earlier one
/// of the same name.
fn parameters(name: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut parts: Vec<&str> = name.split(';').collect();
    while parts.last().is_some_and(|last| last.is_empty()) {
        parts.pop();
    }
    for part in parts.into_iter().skip(1) {
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        let key = key.trim().to_lowercase();
        match found.iter_mut().find(|(other, _)| *other == key) {
            Some(slot) => slot.1 = value.trim().to_owned(),
            None => found.push((key, value.trim().to_owned())),
        }
    }
    found
}
