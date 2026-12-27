//! The per-file summaries of the symbols stage, kept in the analysis cache by the content of the
//! file, so an edit summarizes only the edited file and the stage recomputes the cross-file join.

use super::summary_of;
use crate::application::rule::cache::digest;
use crate::application::rule::frontend::FrontendSupport;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{FileSummary, Reference, SourceUnit, Span, Symbol};
use ward_analysis_api::domain::port::{AnalysisCache, DependencySupport};

/// What the summaries of a run cost: files summarized and files read from the cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SummaryWork {
    /// Files parsed and summarized in this run.
    pub summarized: usize,
    /// Files whose summary came from the cache.
    pub cached: usize,
}

/// The cache key of the summary of `unit`: the version and `extra` of the run, and the path,
/// language and text of the unit.
fn key(version: &str, extra: &str, unit: &SourceUnit) -> String {
    digest(&[version, "symbols-summary", extra, unit.path(), &format!("{:?}", unit.language()), &sha256(unit.text())])
}

/// The summary of each unit that has one, from the cache when the file's content is unchanged.
pub(in crate::application::rule) fn summaries(
    cache: &dyn AnalysisCache,
    (version, extra): (&str, &str),
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
) -> (BTreeMap<String, FileSummary>, SummaryWork) {
    let mut found = BTreeMap::new();
    let mut work = SummaryWork::default();
    for unit in units {
        let key = key(version, extra, unit);
        let summary = match cache.read(&key).and_then(|text| decode(&text)) {
            Some(entry) => {
                work.cached += 1;
                entry.0
            }
            None => {
                work.summarized += 1;
                let summary = summary_of(unit, frontends, dependencies);
                cache.write(&key, &encode(summary.as_ref()));
                summary
            }
        };
        if let Some(summary) = summary {
            found.insert(unit.path().to_owned(), summary);
        }
    }
    log::debug!("event=symbols-summary-cache summarized={} cached={}", work.summarized, work.cached);
    (found, work)
}

fn encode(summary: Option<&FileSummary>) -> String {
    let Some(summary) = summary else {
        return Value::Null.to_string();
    };
    json!({
        "path": summary.path,
        "exports": summary.exports.iter().map(encode_symbol).collect::<Vec<_>>(),
        "imports": summary.imports.iter().map(encode_reference).collect::<Vec<_>>(),
        "declared": summary.declared.iter().map(encode_symbol).collect::<Vec<_>>(),
        "used": summary.used_names,
        "assigned": summary.assigned_names,
    })
    .to_string()
}

fn encode_span(span: &Span) -> Value {
    json!([span.start_line(), span.start_column(), span.end_line(), span.end_column(), span.start_offset(), span.end_offset()])
}

fn encode_symbol(symbol: &Symbol) -> Value {
    json!({ "name": symbol.name, "span": encode_span(&symbol.span), "kind": symbol.kind, "detail": symbol.detail })
}

fn encode_reference(reference: &Reference) -> Value {
    json!({ "specifier": reference.specifier, "span": encode_span(&reference.span), "deferred": reference.deferred })
}

/// What the cache holds for a file: its summary, or none for a file that has no summary.
struct Entry(Option<FileSummary>);

/// The entry in `text`; none when `text` is not one of ours, so the file is summarized again.
fn decode(text: &str) -> Option<Entry> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.is_null() {
        return Some(Entry(None));
    }
    Some(Entry(Some(FileSummary {
        path: value.get("path")?.as_str()?.to_owned(),
        exports: symbols(value.get("exports")?)?,
        imports: value.get("imports")?.as_array()?.iter().map(decode_reference).collect::<Option<_>>()?,
        declared: symbols(value.get("declared")?)?,
        used_names: names(value.get("used")?)?,
        assigned_names: names(value.get("assigned")?)?,
        // Only the flows of taint rules read these, from summaries that are never cached.
        declared_types: BTreeSet::new(),
        base_types: BTreeSet::new(),
        global_imports: BTreeSet::new(),
        types_digest: String::new(),
    })))
}

fn names(value: &Value) -> Option<BTreeSet<String>> {
    value.as_array()?.iter().map(|name| name.as_str().map(str::to_owned)).collect()
}

fn symbols(value: &Value) -> Option<Vec<Symbol>> {
    value.as_array()?.iter().map(decode_symbol).collect()
}

/// The numbers a span is stored as: where it starts and ends, by line, column and offset.
const SPAN_FIELDS: usize = 6;

fn decode_span(value: &Value) -> Option<Span> {
    let at = |index: usize| value.get(index)?.as_u64().and_then(|n| usize::try_from(n).ok());
    let fields: Vec<usize> = (0..SPAN_FIELDS).map(at).collect::<Option<_>>()?;
    let [a, b, c, d, e, f] = fields[..] else { return None };
    Span::new(a, b, c, d, e, f).ok()
}

fn decode_symbol(value: &Value) -> Option<Symbol> {
    let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
    Some(Symbol { name: text("name")?, span: decode_span(value.get("span")?)?, kind: text("kind")?, detail: text("detail")? })
}

fn decode_reference(value: &Value) -> Option<Reference> {
    Some(Reference {
        specifier: value.get("specifier")?.as_str()?.to_owned(),
        span: decode_span(value.get("span")?)?,
        deferred: value.get("deferred")?.as_bool()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(line: usize) -> Span {
        Span::new(line, 2, line, 5, 10, 13).expect("span")
    }

    fn reference(specifier: &str, line: usize, deferred: bool) -> Reference {
        Reference { specifier: specifier.to_owned(), span: span(line), deferred }
    }

    fn symbol(name: &str, line: usize) -> Symbol {
        Symbol { name: name.to_owned(), span: span(line), kind: "function".to_owned(), detail: "d".to_owned() }
    }

    fn sample() -> FileSummary {
        FileSummary {
            path: "pkg/a.py".to_owned(),
            exports: vec![symbol("run", 1)],
            imports: vec![reference("pkg.b", 2, false), reference("pkg.c", 3, true)],
            declared: vec![symbol("helper", 4)],
            used_names: BTreeSet::from(["os".to_owned()]),
            assigned_names: BTreeSet::from(["x".to_owned()]),
            declared_types: BTreeSet::new(),
            base_types: BTreeSet::new(),
            global_imports: BTreeSet::new(),
            types_digest: String::new(),
        }
    }

    #[test]
    fn a_summary_with_runtime_and_deferred_imports_decodes_equal_to_what_was_encoded() {
        let summary = sample();
        let decoded = decode(&encode(Some(&summary))).expect("entry").0.expect("summary");
        assert_eq!(decoded, summary);
        assert!(!decoded.imports[0].deferred);
        assert!(decoded.imports[1].deferred);
    }

    #[test]
    fn a_file_without_a_summary_decodes_to_an_entry_without_one() {
        assert!(decode(&encode(None)).expect("entry").0.is_none());
    }

    #[test]
    fn text_that_is_not_an_entry_does_not_decode() {
        assert!(decode("not json").is_none());
        assert!(decode(r#"{"path":"a.py"}"#).is_none());
    }

    #[test]
    fn a_reference_round_trips_through_its_encoding() {
        let original = reference("pkg.b", 7, true);
        assert_eq!(decode_reference(&encode_reference(&original)), Some(original));
    }
}
