//! The keys of a `secrets` check: `scan-history`, `history-since`, `exclude-paths` and the generic
//! `[checks.<name>.prompts]` table. No other key beyond the common ones is accepted, and
//! `history-since` needs `scan-history`.

use crate::domain::config::{SecretsSettings, WardError};
use toml::{Table, Value};

/// Digits of a year in `yyyy-MM-dd`.
const YEAR_DIGITS: usize = 4;
/// A leap year comes every four years, except centuries that are not a multiple of 400.
const LEAP_YEAR_CYCLE: u32 = 4;
const LEAP_CENTURY_CYCLE: u32 = 400;
const FEBRUARY: u32 = 2;
const APRIL: u32 = 4;
const JUNE: u32 = 6;
const SEPTEMBER: u32 = 9;
const NOVEMBER: u32 = 11;
const FEBRUARY_DAYS: u32 = 28;
const LEAP_FEBRUARY_DAYS: u32 = 29;
const SHORT_MONTH_DAYS: u32 = 30;
const LONG_MONTH_DAYS: u32 = 31;
const KEYS: [&str; 8] = ["uses", "enabled", "profiles", "paths", "prompts", "scan-history", "history-since", "exclude-paths"];

/// The options of `gate`; the defaults for any other type, which cannot carry a `prompts` table.
pub fn parse(at: &str, gate_type: &str, gate: &Table) -> Result<SecretsSettings, WardError> {
    if gate_type != "secrets" {
        return prompts_on_other_check(at, gate).map(|()| SecretsSettings::default());
    }
    if let Some(key) = gate.keys().find(|key| !KEYS.contains(&key.as_str())) {
        return Err(WardError::new(format!("'{at}.{key}' is not a key of a secrets check")));
    }
    let scan_history = scan_history(at, gate)?;
    Ok(SecretsSettings { scan_history, history_since: since(at, gate, scan_history)?, scan_prompts: prompts(at, gate)? })
}

fn scan_history(at: &str, gate: &Table) -> Result<bool, WardError> {
    match gate.get("scan-history") {
        None => Ok(false),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(WardError::new(format!("'{at}.scan-history' must be true or false"))),
    }
}

fn since(at: &str, gate: &Table, scan: bool) -> Result<Option<String>, WardError> {
    let Some(value) = gate.get("history-since") else { return Ok(None) };
    let key = format!("{at}.history-since");
    if !scan {
        return Err(WardError::new(format!("'{key}' needs '{at}.scan-history = true'")));
    }
    value.as_str().filter(|day| is_iso_date(day)).map(|day| Some(day.to_owned())).ok_or_else(|| WardError::new(format!("'{key}' must be an ISO date such as 2026-01-01")))
}

/// `yyyy-MM-dd` naming a day of the calendar.
fn is_iso_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else { return false };
    let digits = |part: &str, width: usize| part.len() == width && part.bytes().all(|b| b.is_ascii_digit());
    if !(digits(year, YEAR_DIGITS) && digits(month, 2) && digits(day, 2)) {
        return false;
    }
    let (year, month, day): (u32, u32, u32) = (year.parse().unwrap_or(0), month.parse().unwrap_or(0), day.parse().unwrap_or(0));
    let leap = year % LEAP_YEAR_CYCLE == 0 && (year % 100 != 0 || year % LEAP_CENTURY_CYCLE == 0);
    let longest = match month {
        FEBRUARY if leap => LEAP_FEBRUARY_DAYS,
        FEBRUARY => FEBRUARY_DAYS,
        APRIL | JUNE | SEPTEMBER | NOVEMBER => SHORT_MONTH_DAYS,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => LONG_MONTH_DAYS,
        _ => 0,
    };
    (1..=longest).contains(&day)
}

fn prompts_on_other_check(at: &str, gate: &Table) -> Result<(), WardError> {
    if !gate.contains_key("prompts") {
        return Ok(());
    }
    let name = at.split_once('.').map_or(at, |(_, name)| name);
    Err(WardError::new(format!("'{at}.prompts': check '{name}' does not scan prompts; only these checks do: [secrets]")))
}

fn prompts(at: &str, gate: &Table) -> Result<bool, WardError> {
    let Some(value) = gate.get("prompts") else { return Ok(false) };
    let key = format!("{at}.prompts");
    let Value::Table(table) = value else { return Err(WardError::new(format!("'{key}' must be a table"))) };
    if let Some(name) = table.keys().find(|name| name.as_str() != "enabled") {
        return Err(WardError::new(format!("'{key}.{name}' is not a key of a prompts table")));
    }
    match table.get("enabled") {
        None => Ok(false),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(WardError::new(format!("'{key}.enabled' must be true or false"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(gate_type: &str, text: &str) -> Result<SecretsSettings, String> {
        parse("checks.s", gate_type, &text.parse::<Table>().expect("toml")).map_err(|error| error.to_string())
    }

    #[test]
    fn history_and_prompts_are_read_and_checked() {
        assert_eq!(parsed("secrets", ""), Ok(SecretsSettings::default()));
        let all = parsed("secrets", "scan-history = true\nhistory-since = \"2026-02-28\"\n[prompts]\nenabled = true");
        assert_eq!(all, Ok(SecretsSettings { scan_history: true, history_since: Some("2026-02-28".to_owned()), scan_prompts: true }));
        assert_eq!(parsed("secrets", "history-since = \"2026-01-01\""), Err("'checks.s.history-since' needs 'checks.s.scan-history = true'".to_owned()));
        for bad in ["2026-02-30", "2026-1-1", "yesterday", "2026-13-01"] {
            let error = parsed("secrets", &format!("scan-history = true\nhistory-since = \"{bad}\"")).unwrap_err();
            assert_eq!(error, "'checks.s.history-since' must be an ISO date such as 2026-01-01", "{bad}");
        }
        assert!(is_iso_date("2024-02-29") && !is_iso_date("2023-02-29") && !is_iso_date("1900-02-29") && is_iso_date("2000-02-29"));
        assert!(parsed("secrets", "history-since = 2026-01-01\nscan-history = true").is_err());
    }

    #[test]
    fn unknown_keys_and_bad_tables_are_refused_and_other_checks_take_no_prompts() {
        assert_eq!(parsed("secrets", "colour = 1"), Err("'checks.s.colour' is not a key of a secrets check".to_owned()));
        assert_eq!(parsed("secrets", "scan-history = 1"), Err("'checks.s.scan-history' must be true or false".to_owned()));
        assert_eq!(parsed("secrets", "prompts = 1"), Err("'checks.s.prompts' must be a table".to_owned()));
        assert_eq!(parsed("secrets", "[prompts]\nother = 1"), Err("'checks.s.prompts.other' is not a key of a prompts table".to_owned()));
        assert_eq!(parsed("secrets", "[prompts]\nenabled = 1"), Err("'checks.s.prompts.enabled' must be true or false".to_owned()));
        assert!(parsed("coverage", "[prompts]\nenabled = true").unwrap_err().contains("does not scan prompts; only these checks do: [secrets]"));
        assert_eq!(parsed("coverage", "scan-history = true"), Ok(SecretsSettings::default()));
    }
}
