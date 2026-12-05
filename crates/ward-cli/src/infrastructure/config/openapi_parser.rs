//! Parses the `spec` and `base` options of an `openapi-*` check.

use crate::domain::config::{DEFAULT_OPENAPI_BASE, OpenApiSettings, WardError};
use toml::{Table, Value};

const OPENAPI_TYPES: [&str; 3] = ["openapi-lint", "openapi-diff", "openapi-compat"];

/// The options of an `openapi-*` check; none for other checks and for a disabled check without a
/// `spec`.
pub fn parse(at: &str, gate_type: &str, gate: &Table, enabled: bool) -> Result<Option<OpenApiSettings>, WardError> {
    if !OPENAPI_TYPES.contains(&gate_type) {
        return Ok(None);
    }
    let Some(spec) = text(at, gate, "spec")? else {
        return if enabled {
            Err(WardError::new(format!("'{at}.spec' is required for an enabled OpenAPI gate")))
        } else {
            Ok(None)
        };
    };
    let base = text(at, gate, "base")?.unwrap_or_else(|| DEFAULT_OPENAPI_BASE.to_owned());
    let rules_file = text(at, gate, "rules-file")?;
    Ok(Some(OpenApiSettings { spec, base, rules_file }))
}

fn text(at: &str, gate: &Table, name: &str) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get(name) else {
        return Ok(None);
    };
    match value {
        Value::String(text) if !text.trim().is_empty() => Ok(Some(text.trim().to_owned())),
        _ => Err(WardError::new(format!("'{at}.{name}' must be a non-blank string"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(gate_type: &str, toml: &str, enabled: bool) -> Result<Option<OpenApiSettings>, WardError> {
        let table: Table = toml.parse().expect("toml");
        parse("checks.g", gate_type, &table, enabled)
    }

    #[test]
    fn reads_the_spec_and_defaults_the_base_to_origin_main() {
        let settings = parsed("openapi-lint", "spec = \"src/main/resources/openapi.yml\"", true).unwrap().unwrap();
        assert_eq!((settings.spec.as_str(), settings.base.as_str()), ("src/main/resources/openapi.yml", "origin/main"));
    }

    #[test]
    fn reads_a_configured_base() {
        let settings = parsed("openapi-compat", "spec = \"openapi.yaml\"\nbase = \"upstream/develop\"", true).unwrap().unwrap();
        assert_eq!(settings.base, "upstream/develop");
    }

    #[test]
    fn an_enabled_gate_needs_a_spec_and_a_disabled_one_does_not() {
        assert_eq!(parsed("openapi-diff", "", true).unwrap_err().0, "'checks.g.spec' is required for an enabled OpenAPI gate");
        assert_eq!(parsed("openapi-diff", "", false), Ok(None));
    }

    #[test]
    fn options_must_be_non_blank_strings() {
        assert_eq!(parsed("openapi-lint", "spec = 5", true).unwrap_err().0, "'checks.g.spec' must be a non-blank string");
        assert_eq!(
            parsed("openapi-compat", "spec = \"a.yml\"\nbase = \" \"", true).unwrap_err().0,
            "'checks.g.base' must be a non-blank string"
        );
    }

    #[test]
    fn other_gates_have_no_openapi_options() {
        assert_eq!(parsed("tests", "spec = \"a\"", true), Ok(None));
    }
}
