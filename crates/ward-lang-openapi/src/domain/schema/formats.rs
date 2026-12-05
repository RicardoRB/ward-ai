//! The string formats ajv-formats checks. A format it does not know is not checked.
//!
//! shortcut: the patterns of ajv-formats in full mode, without its calendar and leap-second rules
//! beyond month lengths; upgrade when a format's edge cases matter.
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::JavaRegex;

const DAYS: [u32; 13] = [0, 31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const FEBRUARY: usize = 2;
const MAX_HOUR: u32 = 23;
const MAX_MINUTE: u32 = 59;
const MAX_SECOND: u32 = 60;
const MAX_MONTH: usize = 12;
const SECOND_GROUP: usize = 3;
const ZONE_GROUP: usize = 5;

fn compile(pattern: &str) -> JavaRegex {
    JavaRegex::new(pattern).expect("a bundled format pattern is valid")
}

static DATE: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"^(\d{4})-(\d{2})-(\d{2})\z"#));
static TIME: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^(\d{2}):(\d{2}):(\d{2})(\.\d+)?(z|[+-]\d{2}(?::?\d{2})?)?\z"#));
static DATE_TIME: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?is)^(.*?)[t ](.*)\z"#));
static URI: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^[a-z][a-z0-9+.-]*:(?:\/?\/(?:(?:[a-z0-9\-._~!$&'()*+,;=:]|%[0-9a-f]{2})*@)?(?:\[(?:(?:[0-9a-f:.]+)|v[0-9a-f]+\.[a-z0-9\-._~!$&'()*+,;=:]+)\]|(?:[a-z0-9\-._~!$&'()*+,;=]|%[0-9a-f]{2})*)(?::\d*)?(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*|\/(?:(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})+(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*)?|(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})+(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*)(?:\?(?:[a-z0-9\-._~!$&'()*+,;=:@\/?]|%[0-9a-f]{2})*)?(?:#(?:[a-z0-9\-._~!$&'()*+,;=:@\/?]|%[0-9a-f]{2})*)?\z"#));
static URI_REFERENCE: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^(?:[a-z][a-z0-9+.-]*:)?(?:\/?\/(?:(?:[a-z0-9\-._~!$&'()*+,;=:]|%[0-9a-f]{2})*@)?(?:\[(?:(?:[0-9a-f:.]+)|v[0-9a-f]+\.[a-z0-9\-._~!$&'()*+,;=:]+)\]|(?:[a-z0-9\-._~!$&'()*+,;=]|%[0-9a-f]{2})*)(?::\d*)?(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*|\/(?:(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})+(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*)?|(?:[a-z0-9\-._~!$&'()*+,;=@]|%[0-9a-f]{2})+(?:\/(?:[a-z0-9\-._~!$&'()*+,;=:@]|%[0-9a-f]{2})*)*)?(?:\?(?:[a-z0-9\-._~!$&'()*+,;=:@\/?]|%[0-9a-f]{2})*)?(?:#(?:[a-z0-9\-._~!$&'()*+,;=:@\/?]|%[0-9a-f]{2})*)?\z"#));
static EMAIL: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^[a-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[a-z0-9!#$%&'*+/=?^_`{|}~-]+)*@(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\z"#));
static HOSTNAME: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^(?=.{1,253}\.?\z)[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[-0-9a-z]{0,61}[0-9a-z])?)*\.?\z"#));
static IPV4: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"^(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\.){3}(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\z"#));
static IPV6: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^((([0-9a-f]{1,4}:){7}([0-9a-f]{1,4}|:))|(([0-9a-f]{1,4}:){6}(:[0-9a-f]{1,4}|((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3})|:))|(([0-9a-f]{1,4}:){5}(((:[0-9a-f]{1,4}){1,2})|:((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3})|:))|(([0-9a-f]{1,4}:){4}(((:[0-9a-f]{1,4}){1,3})|((:[0-9a-f]{1,4})?:((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}))|:))|(([0-9a-f]{1,4}:){3}(((:[0-9a-f]{1,4}){1,4})|((:[0-9a-f]{1,4}){0,2}:((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}))|:))|(([0-9a-f]{1,4}:){2}(((:[0-9a-f]{1,4}){1,5})|((:[0-9a-f]{1,4}){0,3}:((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}))|:))|(([0-9a-f]{1,4}:){1}(((:[0-9a-f]{1,4}){1,6})|((:[0-9a-f]{1,4}){0,4}:((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}))|:))|(:(((:[0-9a-f]{1,4}){1,7})|((:[0-9a-f]{1,4}){0,5}:((25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}))|:)))(%.+)?\z"#));
static UUID: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"(?i)^(?:urn:uuid:)?[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\z"#));
static BYTE: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?\z"#));
static JSON_POINTER: LazyLock<JavaRegex> = LazyLock::new(|| compile(r#"^(?:\/(?:[^~/]|~0|~1)*)*\z"#));

/// Tells whether `text` is valid for `format`; an unknown format accepts anything.
pub(super) fn valid(format: &str, text: &str) -> bool {
    match format {
        "date" => date(text),
        "time" => time(text),
        "date-time" => date_time(text),
        "uri" => URI.is_match(text),
        "uri-reference" => URI_REFERENCE.is_match(text),
        "email" => EMAIL.is_match(text),
        "hostname" => HOSTNAME.is_match(text),
        "ipv4" => IPV4.is_match(text),
        "ipv6" => IPV6.is_match(text),
        "uuid" => UUID.is_match(text),
        "byte" => BYTE.is_match(text),
        "json-pointer" => JSON_POINTER.is_match(text),
        "regex" => JavaRegex::new(text).is_ok(),
        _ => true,
    }
}

fn number(captures: &ward_analysis_engine::domain::regex::Captures, group: usize) -> u32 {
    captures.get(group).and_then(|text| text.parse().ok()).unwrap_or(u32::MAX)
}

fn date(text: &str) -> bool {
    let Some(found) = DATE.captures(text) else {
        return false;
    };
    let year = number(&found, 1);
    let month = number(&found, 2) as usize;
    let day = number(&found, 3);
    if !(1..=MAX_MONTH).contains(&month) || day < 1 {
        return false;
    }
    let length = if month == FEBRUARY && !leap(year) {
        DAYS[month] - 1
    } else {
        DAYS[month]
    };
    day <= length
}

fn leap(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn time(text: &str) -> bool {
    TIME.captures(text).is_some_and(|found| {
        number(&found, 1) <= MAX_HOUR
            && number(&found, 2) <= MAX_MINUTE
            && number(&found, SECOND_GROUP) <= MAX_SECOND
            && found.get(ZONE_GROUP).is_some()
    })
}

fn date_time(text: &str) -> bool {
    DATE_TIME
        .captures(text)
        .is_some_and(|found| date(found.text(1)) && time(found.text(2)))
}
