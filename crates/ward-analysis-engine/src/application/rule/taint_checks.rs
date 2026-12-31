//! The `taint` check: the specification files of a rule body, read through the source of the
//! language module that bundles them.

use super::body::{BodyError, RuleBody};
use super::registry::{BuiltCheck, CheckFactory, CheckProvider};
use crate::domain::check::TaintCheck;
use crate::domain::flow::taint::{TaintEntry, TaintSpec};
use crate::domain::regex::JavaRegex;
use crate::domain::rule::RuleConfigurationError;
use std::collections::BTreeMap;
use std::sync::Arc;
use toml::{Table, Value};
use ward_analysis_api::domain::ir::{Certainty, Confidence, FlowSiteKind};

/// Reads a bundled taint specification by its path, such as `taint/python/sources.toml`.
pub type SpecSource = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

const MIN_CONFIDENCE: &str = "min-confidence";
const TABLES: [&str; 4] = ["sources", "sinks", "sanitizers", "propagators"];
const KEYS: [&str; 12] = [
    "kind",
    "name",
    "receiver",
    "qualifier",
    "arguments",
    "from",
    "pattern",
    "except-calls",
    "text-calls",
    "assumed",
    "runs-code",
    "markup-only",
];

/// Registers the `taint` check over the specifications that `source` bundles.
pub struct TaintCheckProvider {
    source: SpecSource,
}

impl TaintCheckProvider {
    /// A provider that reads specification files through `source`.
    #[must_use]
    pub fn new(source: SpecSource) -> Self {
        Self { source }
    }
}

impl CheckProvider for TaintCheckProvider {
    fn name(&self) -> &str {
        "taint"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        let source = Arc::clone(&self.source);
        BTreeMap::from([(
            "taint".to_owned(),
            CheckFactory::new(move |body: &RuleBody| build(body, &source)),
        )])
    }
}

fn build(body: &RuleBody, source: &SpecSource) -> Result<BuiltCheck, BodyError> {
    let mut specs = Vec::new();
    for path in body.string_list("specs")? {
        let text = source(&path).ok_or_else(|| {
            BodyError::Configuration(RuleConfigurationError::new(format!(
                "taint specification {path} is not bundled"
            )))
        })?;
        specs.push(parse_spec(&path, &text).map_err(BodyError::Configuration)?);
    }
    let key = body.string_or(MIN_CONFIDENCE, "proven")?;
    let minimum = Confidence::by_key(&key).ok_or_else(|| {
        BodyError::Configuration(RuleConfigurationError::new(format!(
            "'{MIN_CONFIDENCE}' must be proven or possible, not '{key}'"
        )))
    })?;
    let certainty = body.string_or("certainty", "high")?;
    let certainty = Certainty::by_key(&certainty).ok_or_else(|| {
        BodyError::Configuration(RuleConfigurationError::new(format!("certainty must be high or low, not '{certainty}'")))
    })?;
    Ok(BuiltCheck::Unit(Box::new(TaintCheck::new(
        &TaintSpec::combine(&specs),
        body.required("message")?,
        minimum,
    )
    .certainty(certainty)
    .identity_text_is_clean(body.boolean_or("identity-text-is-clean", false)?)
    .server_only(body.string_or("scope", "")? == "server")
    .project_flows(body.boolean_or("project-flows", false)?))))
}

fn problem(message: String) -> RuleConfigurationError {
    RuleConfigurationError::new(message)
}

/// The specification in `text`, a file named `file`.
///
/// # Errors
/// Fails when the file is not valid TOML, has an unknown table or key, or an entry is incomplete.
pub fn parse_spec(file: &str, text: &str) -> Result<TaintSpec, RuleConfigurationError> {
    let toml: Table = text
        .parse()
        .map_err(|_| problem(format!("taint specification {file} is not valid TOML")))?;
    if let Some(table) = toml.keys().find(|key| !TABLES.contains(&key.as_str())) {
        return Err(problem(format!(
            "taint specification {file} has an unknown table '{table}'"
        )));
    }
    Ok(TaintSpec::new(
        entries(file, &toml, "sources", &["call", "member", "parameter", "literal"])?,
        entries(file, &toml, "sinks", &["call", "member-write", "string"])?,
        entries(file, &toml, "sanitizers", &["call", "member", "query-part", "validated"])?,
        entries(file, &toml, "propagators", &["call"])?,
    ))
}

fn entries(
    file: &str,
    toml: &Table,
    table: &str,
    kinds: &[&str],
) -> Result<Vec<TaintEntry>, RuleConfigurationError> {
    let Some(value) = toml.get(table) else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(problem(format!(
            "taint specification {file}: [{table}] must be a list of tables"
        )));
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let Value::Table(entry) = item else {
                return Err(problem(format!(
                    "taint specification {file}: [{table}] must be a list of tables"
                )));
            };
            let where_ = format!("entry {} of [{table}] in {file}", index + 1);
            parse_entry(&where_, table, entry, kinds)
        })
        .collect()
}

fn kind_of(name: &str) -> FlowSiteKind {
    match name {
        "member" => FlowSiteKind::MemberRead,
        "member-write" => FlowSiteKind::MemberWrite,
        "parameter" => FlowSiteKind::Parameter,
        "string" => FlowSiteKind::StringBuild,
        "literal" => FlowSiteKind::Literal,
        "query-part" => FlowSiteKind::QueryPart,
        "validated" => FlowSiteKind::Validated,
        _ => FlowSiteKind::Call,
    }
}

fn parse_entry(
    where_: &str,
    table: &str,
    entry: &Table,
    kinds: &[&str],
) -> Result<TaintEntry, RuleConfigurationError> {
    if let Some(key) = entry.keys().find(|key| !KEYS.contains(&key.as_str())) {
        return Err(problem(format!("{where_} has an unknown key '{key}'")));
    }
    let kind = text(where_, entry, "kind")?;
    if !kinds.contains(&kind.as_str()) {
        return Err(problem(format!(
            "{where_} has kind '{kind}', which {table} do not accept"
        )));
    }
    if kind == "string" || kind == "literal" {
        return pattern_entry(where_, kind_of(&kind), entry);
    }
    site_entry(where_, table, &kind, entry)
}

fn site_entry(
    where_: &str,
    table: &str,
    kind: &str,
    entry: &Table,
) -> Result<TaintEntry, RuleConfigurationError> {
    if entry.contains_key("pattern") {
        return Err(problem(format!(
            "{where_} names a pattern, which only string sinks take"
        )));
    }
    let arguments = if table == "propagators" {
        from_positions(where_, entry)?
    } else {
        argument_positions(where_, table, entry)?
    };
    let mut found = TaintEntry::new(
        kind_of(kind),
        text(where_, entry, "name")?,
        optional(where_, entry, "receiver")?,
        optional(where_, entry, "qualifier")?,
        arguments,
    );
    found.except_calls = calls(where_, table, entry, "except-calls")?;
    found.text_calls = calls(where_, table, entry, "text-calls")?;
    found.assumptions = assumed(where_, table, entry)?;
    found.runs_code = flag(where_, table, entry, "runs-code", "sinks")?;
    found.markup_only = flag(where_, table, entry, "markup-only", "sanitizers")?;
    Ok(found)
}

fn flag(where_: &str, table: &str, entry: &Table, key: &str, taker: &str) -> Result<bool, RuleConfigurationError> {
    match entry.get(key) {
        None => Ok(false),
        Some(Value::Boolean(value)) if table == taker => Ok(*value),
        Some(_) => Err(problem(format!("{where_} names {key}, which only {taker} take, as true or false"))),
    }
}

fn pattern_entry(
    where_: &str,
    kind: FlowSiteKind,
    entry: &Table,
) -> Result<TaintEntry, RuleConfigurationError> {
    let pattern = text(where_, entry, "pattern")?;
    let regex = JavaRegex::new(&pattern)
        .map_err(|_| problem(format!("{where_} has an invalid pattern")))?;
    let mut found = TaintEntry::new(kind, "", None, None, Vec::new());
    found.pattern = Some(regex);
    Ok(found)
}

fn text(where_: &str, entry: &Table, key: &str) -> Result<String, RuleConfigurationError> {
    match entry.get(key) {
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(value.clone()),
        _ => Err(problem(format!("{where_} has no {key}"))),
    }
}

fn optional(
    where_: &str,
    entry: &Table,
    key: &str,
) -> Result<Option<String>, RuleConfigurationError> {
    match entry.get(key) {
        None => Ok(None),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.clone())),
        Some(_) => Err(problem(format!("{where_} has an empty {key}"))),
    }
}

fn argument_positions(
    where_: &str,
    table: &str,
    entry: &Table,
) -> Result<Vec<usize>, RuleConfigurationError> {
    let Some(value) = entry.get("arguments") else {
        return if table == "sinks" {
            Err(problem(format!("{where_} names no argument positions")))
        } else {
            Ok(Vec::new())
        };
    };
    if table != "sinks" {
        return Err(problem(format!(
            "{where_} names argument positions, which only sinks take"
        )));
    }
    let Value::Array(items) = value else {
        return Err(problem(format!("{where_} names no argument positions")));
    };
    if items.is_empty() {
        return Err(problem(format!("{where_} names no argument positions")));
    }
    items
        .iter()
        .map(|item| position(item).ok_or_else(|| {
            problem(format!("{where_} has an argument position that is not 0 or more"))
        }))
        .collect()
}

fn position(value: &Value) -> Option<usize> {
    match value {
        Value::Integer(number) => usize::try_from(*number).ok(),
        _ => None,
    }
}

fn from_positions(where_: &str, entry: &Table) -> Result<Vec<usize>, RuleConfigurationError> {
    let Some(value) = entry.get("from") else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = value else {
        return Err(problem(format!("{where_} has a 'from' that is not a list")));
    };
    let mut positions = Vec::new();
    for item in items {
        match (position(item), item) {
            (Some(index), _) => positions.push(index),
            (None, Value::String(name)) if name == "receiver" => {}
            _ => {
                return Err(problem(format!(
                    "{where_} has a 'from' input that is neither a position nor 'receiver'"
                )));
            }
        }
    }
    Ok(positions)
}

fn assumed(
    where_: &str,
    table: &str,
    entry: &Table,
) -> Result<Vec<String>, RuleConfigurationError> {
    match entry.get("assumed") {
        None => Ok(Vec::new()),
        Some(Value::String(reason)) if table == "sources" && !reason.trim().is_empty() => {
            Ok(vec![reason.clone()])
        }
        Some(_) => Err(problem(format!(
            "{where_} names assumed, which only sources take, with a reason"
        ))),
    }
}

fn calls(
    where_: &str,
    table: &str,
    entry: &Table,
    key: &str,
) -> Result<Vec<String>, RuleConfigurationError> {
    match entry.get(key) {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) if table == "sinks" => Ok(items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect()),
        Some(_) => Err(problem(format!(
            "{where_} names {key}, which only sinks take"
        ))),
    }
}
