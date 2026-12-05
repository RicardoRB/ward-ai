//! `Package.resolved`, versions 1 to 3: what SwiftPM pinned.

use super::locations::normalize;
use crate::domain::dependency::{Ecosystem, PackageId};
use serde_json::{Map, Value};

const LOCAL: &str = "local";

#[derive(Debug, Clone)]
pub struct Pin {
    pub id: PackageId,
    pub released: bool,
    /// The lower-case identity SwiftPM gives the package.
    pub identity: String,
}

pub fn read(text: &str) -> Result<Vec<Pin>, String> {
    let parsed: Value = serde_json::from_str(text).map_err(|_| "it is not valid JSON".to_owned())?;
    let root = parsed.as_object().ok_or("it is not a JSON object")?;
    let version = match root.get("version").and_then(Value::as_i64) {
        Some(number @ 1..=3) => number,
        _ => return Err(format!("unsupported version {}", root.get("version").map_or_else(|| "null".to_owned(), ToString::to_string))),
    };
    let pins = match root.get("object").and_then(Value::as_object) {
        Some(object) if version == 1 => object.get("pins"),
        _ => root.get("pins"),
    };
    pins.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).map(|pin| to_pin(pin, version)).collect()
}

fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    map.get(key).and_then(Value::as_str).unwrap_or("")
}

fn to_pin(pin: &Map<String, Value>, version: i64) -> Result<Pin, String> {
    let first = version == 1;
    let location = text(pin, if first { "repositoryURL" } else { "location" });
    let identity = text(pin, if first { "package" } else { "identity" });
    let state = pin.get("state").and_then(Value::as_object).cloned().unwrap_or_default();
    let name = normalize(if location.is_empty() { identity } else { location });
    if name.is_empty() {
        return Err("a pin has neither a location nor an identity".to_owned());
    }
    let kind = text(pin, "kind");
    let release = !text(&state, "version").is_empty() && kind != "localSourceControl" && kind != "fileSystem";
    let exact = if release { text(&state, "version") } else { text(&state, "revision") };
    Ok(Pin { id: PackageId::new(Ecosystem::SwiftUrl, &name, if exact.is_empty() { LOCAL } else { exact }), released: release, identity: identity.to_lowercase() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(text: &str) -> Vec<String> {
        read(text).unwrap().iter().map(|pin| format!("{} {} {} {}", pin.id.name, pin.id.version, pin.released, pin.identity)).collect()
    }

    #[test]
    fn the_three_versions_read_their_pins() {
        let v1 = r#"{"version":1,"object":{"pins":[{"package":"Log","repositoryURL":"https://github.com/apple/swift-log.git","state":{"version":"1.2.0","revision":"r"}}]}}"#;
        let v2 = r#"{"version":2,"pins":[{"identity":"swift-nio","location":"https://github.com/apple/swift-nio","state":{"revision":"abc"}},{"identity":"Loc","location":"/Users/x/loc","kind":"fileSystem","state":{"version":"1.0.0"}},{"identity":"bare","location":"","state":{}}]}"#;
        assert_eq!(summary(v1), ["github.com/apple/swift-log 1.2.0 true log"]);
        assert_eq!(summary(v2), ["github.com/apple/swift-nio abc false swift-nio", "/users/x/loc local false loc", "bare local false bare"]);
        assert_eq!(summary(r#"{"version":3}"#).len(), 0);
    }

    #[test]
    fn a_broken_file_names_the_problem() {
        assert_eq!(read("{").unwrap_err(), "it is not valid JSON");
        assert_eq!(read("[]").unwrap_err(), "it is not a JSON object");
        assert_eq!(read("{}").unwrap_err(), "unsupported version null");
        assert_eq!(read(r#"{"version":4}"#).unwrap_err(), "unsupported version 4");
        assert_eq!(read(r#"{"version":2,"pins":[{"state":{}}]}"#).unwrap_err(), "a pin has neither a location nor an identity");
    }
}
