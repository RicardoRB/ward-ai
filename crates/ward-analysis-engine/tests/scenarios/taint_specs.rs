//! The taint specification files and the `taint` check that reads them.
use super::taint::{DIRECT, direct};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{
    AnalysisLanguage, Confidence, FlowSiteKind, SourceUnit, Span, SyntaxNode,
};
use ward_analysis_engine::application::rule::{
    BuiltCheck, CheckProvider, RuleBody, SpecSource, TaintCheckProvider, parse_spec,
};
use ward_analysis_engine::domain::check::{FlowView, UnitViews};

const FULL: &str = r#"
[[sources]]
kind = "call"
name = "src"
receiver = "mod"
assumed = "the library may sanitize"

[[sources]]
kind = "member"
name = "field"
qualifier = "request"

[[sources]]
kind = "parameter"
name = "ward:tainted-parameter"

[[sources]]
kind = "literal"
pattern = "^secret"

[[sinks]]
kind = "call"
name = "sink"
arguments = [0, 1]
except-calls = ["escape"]
text-calls = ["render"]

[[sinks]]
kind = "member-write"
name = "inner"
arguments = [0]

[[sinks]]
kind = "string"
pattern = "select"

[[sanitizers]]
kind = "call"
name = "scrub"

[[sanitizers]]
kind = "member"
name = "safe"

[[sanitizers]]
kind = "query-part"
name = "part"

[[sanitizers]]
kind = "validated"
name = "host"

[[propagators]]
kind = "call"
name = "join"
from = [0, "receiver"]
"#;

#[test]
fn a_specification_with_every_kind_of_entry_is_read() {
    let spec = parse_spec("full.toml", FULL).expect("spec");
    assert_eq!(spec.sources.len(), 4);
    assert_eq!(spec.sources[0].receiver.as_deref(), Some("mod"));
    assert_eq!(spec.sources[0].assumptions, ["the library may sanitize"]);
    assert_eq!(spec.sources[1].kind, FlowSiteKind::MemberRead);
    assert_eq!(spec.sources[2].kind, FlowSiteKind::Parameter);
    assert_eq!(spec.sources[3].kind, FlowSiteKind::Literal);
    assert_eq!(spec.sinks[0].arguments, [0, 1]);
    assert_eq!(spec.sinks[0].except_calls, ["escape"]);
    assert_eq!(spec.sinks[0].text_calls, ["render"]);
    assert_eq!(spec.sinks[1].kind, FlowSiteKind::MemberWrite);
    assert_eq!(spec.sinks[2].kind, FlowSiteKind::StringBuild);
    assert_eq!(spec.sanitizers[2].kind, FlowSiteKind::QueryPart);
    assert_eq!(spec.sanitizers[3].kind, FlowSiteKind::Validated);
    assert_eq!(spec.propagators[0].arguments, [0]);
}

#[test]
fn a_specification_with_a_mistake_is_refused_and_says_which() {
    let cases = [
        ("[", "not valid TOML"),
        ("[[wrong]]\nkind = \"call\"", "unknown table 'wrong'"),
        ("sources = 1", "must be a list of tables"),
        ("sources = [1]", "must be a list of tables"),
        (
            "[[sources]]\nkind = \"call\"\nname = \"a\"\nextra = 1",
            "unknown key 'extra'",
        ),
        (
            "[[sinks]]\nkind = \"member\"\nname = \"a\"\narguments = [0]",
            "do not accept",
        ),
        ("[[sources]]\nkind = \"call\"", "has no name"),
        (
            "[[sinks]]\nkind = \"call\"\nname = \"a\"",
            "names no argument positions",
        ),
        (
            "[[sinks]]\nkind = \"call\"\nname = \"a\"\narguments = 0",
            "names no argument positions",
        ),
        (
            "[[sinks]]\nkind = \"call\"\nname = \"a\"\narguments = []",
            "names no argument positions",
        ),
        (
            "[[sinks]]\nkind = \"call\"\nname = \"a\"\narguments = [-1]",
            "not 0 or more",
        ),
        (
            "[[sources]]\nkind = \"call\"\nname = \"a\"\narguments = [0]",
            "only sinks take",
        ),
        (
            "[[sources]]\nkind = \"call\"\nname = \"a\"\npattern = \"x\"",
            "only string sinks take",
        ),
        ("[[sinks]]\nkind = \"string\"", "has no pattern"),
        (
            "[[sinks]]\nkind = \"string\"\npattern = \"(\"",
            "invalid pattern",
        ),
        (
            "[[propagators]]\nkind = \"call\"\nname = \"a\"\nfrom = 0",
            "not a list",
        ),
        (
            "[[propagators]]\nkind = \"call\"\nname = \"a\"\nfrom = [\"x\"]",
            "neither a position",
        ),
        (
            "[[sinks]]\nkind = \"call\"\nname = \"a\"\narguments = [0]\nassumed = \"r\"",
            "only sources take",
        ),
        (
            "[[sources]]\nkind = \"call\"\nname = \"a\"\nexcept-calls = [\"b\"]",
            "only sinks take",
        ),
        (
            "[[sources]]\nkind = \"call\"\nname = \"a\"\nruns-code = true",
            "only sinks take",
        ),
        (
            "[[sinks]]\nkind = \"call\"\nname = \"a\"\narguments = [0]\nmarkup-only = true",
            "only sanitizers take",
        ),
        (
            "[[sources]]\nkind = \"call\"\nname = \"a\"\nreceiver = \"\"",
            "empty receiver",
        ),
    ];
    for (text, reason) in cases {
        let error = parse_spec("bad.toml", text).expect_err(text);
        assert!(error.to_string().contains(reason), "{text}: {error}");
    }
}

#[test]
fn sinks_that_run_code_are_analysed_apart_from_sanitizers_that_clean_for_markup_only() {
    let text = "[[sinks]]\nkind = \"call\"\nname = \"write\"\narguments = [0]\n\
        [[sinks]]\nkind = \"call\"\nname = \"eval\"\narguments = [0]\nruns-code = true\n\
        [[sanitizers]]\nkind = \"call\"\nname = \"number\"\n\
        [[sanitizers]]\nkind = \"call\"\nname = \"html\"\nmarkup-only = true\n";
    let spec = parse_spec("markup.toml", text).expect("spec");
    let names = |entries: &[ward_analysis_engine::domain::flow::taint::TaintEntry]| entries.iter().map(|entry| entry.name.clone()).collect::<Vec<_>>();
    let passes = spec.passes();
    let found: Vec<_> = passes.iter().map(|pass| (names(&pass.sinks), names(&pass.sanitizers))).collect();
    let owned = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
    assert_eq!(found, [(owned(&["write"]), owned(&["number", "html"])), (owned(&["eval"]), owned(&["number"]))]);
    let plain = parse_spec("plain.toml", "[[sinks]]\nkind = \"call\"\nname = \"eval\"\narguments = [0]\nruns-code = true\n").expect("spec");
    assert_eq!(plain.passes().len(), 1, "no sanitizer is limited");
}

fn provider(files: &'static [(&'static str, &'static str)]) -> TaintCheckProvider {
    let source: SpecSource = Arc::new(move |path: &str| {
        files
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, text)| (*text).to_owned())
    });
    TaintCheckProvider::new(source)
}

const FILES: &[(&str, &str)] = &[(
    "a.toml",
    "[[sources]]\nkind = \"call\"\nname = \"src\"\n[[sinks]]\nkind = \"call\"\nname = \"sink\"\narguments = [0]\n",
)];

fn built(body: &str) -> Result<BuiltCheck, String> {
    let provider = provider(FILES);
    let factories = provider.checks();
    let body = RuleBody::parse(body).map_err(|error| error.to_string())?;
    factories["taint"]
        .create(&body)
        .map_err(|error| error.for_check("taint").to_string())
}

fn unit() -> SourceUnit {
    SourceUnit::new("a.py", AnalysisLanguage::Python, "x").expect("unit")
}

fn root() -> SyntaxNode {
    SyntaxNode::leaf("file", Span::new(1, 1, 1, 2, 0, 1).expect("span"))
}

fn views() -> UnitViews {
    UnitViews {
        types: None,
        flow: Some(FlowView {
            graphs: vec![direct(DIRECT)],
            ..FlowView::default()
        }),
        ..UnitViews::default()
    }
}

#[test]
fn the_check_reports_a_flow_with_its_source_and_sink_in_the_message() {
    let check =
        built("check = \"taint\"\nspecs = [\"a.toml\"]\nmessage = \"{source} reaches {sink}\"");
    let Ok(BuiltCheck::Unit(check)) = check else {
        panic!("a unit check");
    };
    assert!(check.matches(&root(), &unit()).is_empty());
    let found = check.matches_viewed(&root(), &unit(), &views());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].message, "src reaches sink");
    assert_eq!(found[0].confidence, Some(Confidence::Proven));
    assert!(
        check
            .matches_viewed(&root(), &unit(), &UnitViews::default())
            .is_empty()
    );
}

#[test]
fn a_rule_naming_a_specification_that_is_not_bundled_or_a_bad_confidence_is_refused() {
    let missing = built("check = \"taint\"\nspecs = [\"b.toml\"]\nmessage = \"m\"");
    assert!(missing.err().expect("an error").contains("not bundled"));
    let level = built(
        "check = \"taint\"\nspecs = [\"a.toml\"]\nmessage = \"m\"\nmin-confidence = \"sure\"",
    );
    assert!(
        level
            .err()
            .expect("an error")
            .contains("proven or possible")
    );
    assert!(built("check = \"taint\"\nspecs = [\"a.toml\"]\nmessage = \"m\"\nmin-confidence = \"possible\"").is_ok());
}
