//! The checks every language shares: `text-pattern`, `count`, `depth`, `identifier-pattern`.
use super::common::{FixedFrontend, branch, leaf, support, unit};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::Python;
use ward_analysis_api::domain::ir::{AnalysisSeverity, SyntaxNode};
use ward_analysis_engine::application::rule::{
    CheckRegistry, CoreCheckProvider, DeclarativeRuleMatcher, RuleEngine,
};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition, RuleMatcher};

/// The messages, with their lines, that `body` reports on `tree` read from `source` at `path`.
pub(super) fn reported(body: &str, path: &str, source: &str, tree: SyntaxNode) -> Vec<String> {
    let registry = CheckRegistry::new(vec![Box::new(CoreCheckProvider)]).expect("registry");
    let engine = RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry)));
    let frontend = Arc::new(FixedFrontend::default().with(path, tree, vec![]));
    let rule = RuleDefinition::new(
        "ward:python/x",
        [Python],
        RuleCapability::Syntax,
        AnalysisSeverity::Warning,
        body,
    )
    .expect("rule");
    let result = engine.run(
        &[unit(path, Python, source)],
        &[support(Python, &frontend)],
        &[rule],
    );
    assert!(
        result.execution_errors().is_empty(),
        "{:?}",
        result.execution_errors()
    );
    result
        .findings()
        .iter()
        .map(|f| {
            format!(
                "{}:{}:{}",
                f.line().unwrap_or(0),
                f.column().unwrap_or(0),
                f.message()
            )
        })
        .collect()
}

fn empty() -> SyntaxNode {
    branch("file", vec![leaf("NAME", "x", 1, 1)])
}

fn failure(body: &str) -> String {
    let registry = CheckRegistry::new(vec![Box::new(CoreCheckProvider)]).expect("registry");
    let matcher = DeclarativeRuleMatcher::new(registry);
    let rule = RuleDefinition::new(
        "ward:python/x",
        [Python],
        RuleCapability::Syntax,
        AnalysisSeverity::Warning,
        body,
    )
    .expect("rule");
    matcher
        .compile(&rule)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default()
}

#[test]
fn a_line_pattern_reports_each_line_past_the_limit() {
    let body = "check = \"text-pattern\"\ntarget = \"lines\"\npattern = \"TODO\"\nlimit = 1\nmessage = \"{value} over {max}\"\n";
    let found = reported(body, "a.py", "TODO a\nok\n  TODO b\r\nTODO c\rx", empty());
    assert_eq!(found, vec!["3:1:TODO b over 1", "4:1:TODO c over 1"]);
}

#[test]
fn a_required_pattern_reports_the_file_when_too_few_lines_match() {
    let body = "check = \"text-pattern\"\ntarget = \"lines\"\npattern = \"^import\"\nrequired = true\nmessage = \"no import\"\n";
    assert_eq!(
        reported(body, "a.py", "x = 1\n", empty()),
        vec!["1:1:no import"]
    );
    assert!(reported(body, "a.py", "import os\n", empty()).is_empty());
    assert_eq!(reported(body, "a.py", "", empty()).len(), 1);
}

#[test]
fn a_match_position_points_at_the_matched_text() {
    let body = "check = \"text-pattern\"\ntarget = \"lines\"\nposition = \"match\"\npattern = \"é+\"\nmessage = \"m\"\n";
    assert_eq!(reported(body, "a.py", "ab ééx\n", empty()), vec!["1:4:m"]);
}

#[test]
fn the_header_and_the_file_name_are_one_item_each() {
    let header = "check = \"text-pattern\"\ntarget = \"header\"\nheader-lines = 2\npattern = \"license\"\nrequired = true\nmessage = \"no header\"\n";
    assert!(reported(header, "a.py", "# a\n# license\nx\n", empty()).is_empty());
    assert_eq!(
        reported(header, "a.py", "# a\nx\n# license\n", empty()),
        vec!["1:1:no header"]
    );
    let name = "check = \"text-pattern\"\ntarget = \"filename\"\npattern = \"^test_\"\nmessage = \"{value}\"\n";
    assert_eq!(
        reported(name, "pkg/test_a.py", "", empty()),
        vec!["1:1:test_a.py"]
    );
    assert!(reported(name, "pkg/a.py", "", empty()).is_empty());
}

#[test]
fn string_and_comment_targets_read_the_nodes_and_code_blanks_them() {
    let tree = branch(
        "file",
        vec![
            leaf("STRING", "\"x\\x08\"", 1, 5),
            leaf("comment", "# bad", 2, 1),
        ],
    );
    let strings = "check = \"text-pattern\"\ntarget = \"strings\"\nkinds = [\"STRING\"]\npattern = \"x\"\nmessage = \"{value}\"\n";
    assert_eq!(
        reported(strings, "a.py", "a = \"x\\x08\"\n# bad\n", tree.clone()),
        vec!["1:5:\"x\\x08\""]
    );
    let comments =
        "check = \"text-pattern\"\ntarget = \"comments\"\npattern = \"bad\"\nmessage = \"c\"\n";
    assert_eq!(
        reported(comments, "a.py", "a = \"x\\x08\"\n# bad\n", tree.clone()),
        vec!["2:1:c"]
    );
    let code =
        "check = \"text-pattern\"\ntarget = \"code\"\npattern = \"bad|x\"\nmessage = \"k\"\n";
    assert!(reported(code, "a.py", "a = \"x\\x08\"\n# bad\n", tree).is_empty());
}

#[test]
fn a_text_pattern_rejects_a_target_and_a_position_it_cannot_serve() {
    let target = "check = \"text-pattern\"\ntarget = \"words\"\npattern = \"a\"\nmessage = \"m\"\n";
    assert!(failure(target).contains("target must be"));
    let at = "check = \"text-pattern\"\ntarget = \"strings\"\nposition = \"match\"\npattern = \"a\"\nmessage = \"m\"\n";
    assert!(failure(at).contains("lines or code"));
    let position = "check = \"text-pattern\"\ntarget = \"lines\"\nposition = \"middle\"\npattern = \"a\"\nmessage = \"m\"\n";
    assert!(failure(position).contains("line or match"));
}

fn funcs() -> SyntaxNode {
    let inner = branch("if_stmt", vec![leaf("kw", "if", 3, 9)]);
    let chained = branch(
        "if_stmt",
        vec![
            leaf("kw", "else", 5, 5),
            branch("if_stmt", vec![leaf("kw", "if", 5, 10)]),
        ],
    );
    let outer = branch(
        "if_stmt",
        vec![
            leaf("kw", "if", 2, 5),
            branch("block", vec![inner, chained]),
        ],
    );
    branch(
        "file",
        vec![leaf("NAME", "f", 1, 1), branch("funcdef", vec![outer])],
    )
}

#[test]
fn count_reports_nodes_with_too_many_counted_descendants() {
    let body = "check = \"count\"\nkinds = [\"funcdef\"]\ncounted = [\"if_stmt\"]\nskip = [\"zzz\"]\nmax = 2\nmessage = \"{value} > {max}\"\n";
    assert_eq!(reported(body, "a.py", "x", funcs()), vec!["2:5:4 > 2"]);
}

#[test]
fn count_reports_only_above_the_limit_and_can_report_at_the_first_excess_node() {
    let body = "check = \"count\"\nkinds = [\"funcdef\"]\ncounted = [\"if_stmt\"]\nmax = 4\nmessage = \"{value} > {max}\"\n";
    assert!(reported(body, "a.py", "x", funcs()).is_empty(), "four counted is not above four");
    let excess = body.replace("max = 4", "max = 2\nreport-at = \"first-excess\"");
    assert_eq!(reported(&excess, "a.py", "x", funcs()), vec!["5:5:4 > 2"]);
    let node = excess.replace("first-excess", "node");
    assert_eq!(reported(&node, "a.py", "x", funcs()), vec!["2:5:4 > 2"]);
    let unknown = excess.replace("first-excess", "middle");
    assert!(failure(&unknown).contains("first-excess"));
}

#[test]
fn depth_counts_nesting_and_does_not_count_an_elif_chain() {
    let body = "check = \"depth\"\nkinds = [\"if_stmt\"]\nreset = [\"lambdef\"]\nmax = 1\nmessage = \"{value} deep, max {max}\"\n";
    assert!(reported(body, "a.py", "x", funcs()).is_empty());
    let flat = body.replace("max = 1", "max = 0");
    assert_eq!(
        reported(&flat, "a.py", "x", funcs()),
        vec![
            "3:9:1 deep, max 0",
            "5:5:1 deep, max 0",
            "5:10:1 deep, max 0"
        ]
    );
    let reset =
        "check = \"depth\"\nkinds = [\"if_stmt\"]\nreset = [\"block\"]\nmax = 0\nmessage = \"d\"\n";
    assert!(reported(reset, "a.py", "x", funcs()).is_empty());
}

#[test]
fn identifier_pattern_checks_the_whole_name_and_honours_an_exempt_attribute() {
    let named = |name: &str, extra: Vec<SyntaxNode>| {
        let mut parts = vec![leaf("NAME", name, 1, 5)];
        parts.extend(extra);
        branch("file", vec![branch("funcdef", parts)])
    };
    let body = "check = \"identifier-pattern\"\nkinds = [\"funcdef\"]\nname = \"NAME\"\npattern = \"[a-z_]+\"\nexempt-attribute = \"noqa\"\nmessage = \"{value}\"\n";
    assert_eq!(
        reported(body, "a.py", "x", named("Bad", vec![])),
        vec!["1:5:Bad"]
    );
    assert!(reported(body, "a.py", "x", named("good_name", vec![])).is_empty());
    let exempt = named(
        "Bad",
        vec![branch("FuncAttribute", vec![leaf("NAME", "noqa", 1, 20)])],
    );
    assert!(reported(body, "a.py", "x", exempt).is_empty());
}

#[test]
fn identifier_pattern_reads_a_name_without_the_escape_character_that_wraps_it() {
    let named = |name: &str| branch("file", vec![branch("funcdef", vec![leaf("NAME", name, 1, 5)])]);
    let body = "check = \"identifier-pattern\"\nkinds = [\"funcdef\"]\nname = \"NAME\"\npattern = \"[a-z_]+\"\nmessage = \"{value}\"\n";
    let escaped = format!("{body}escape = '`'\n");
    assert!(reported(&escaped, "a.swift", "x", named("`protocol`")).is_empty());
    assert_eq!(reported(&escaped, "a.swift", "x", named("`Bad`")), vec!["1:5:Bad"]);
    // without the key the backticks are part of the name
    assert_eq!(reported(body, "a.swift", "x", named("`protocol`")), vec!["1:5:`protocol`"]);
    assert!(failure(&format!("{body}escape = \"``\"\n")).contains("escape"));
}

#[test]
fn lines_count_from_the_first_token_that_is_not_blank() {
    let tree = || branch("file", vec![leaf("NL", "\n", 3, 1), leaf("ID", "a", 4, 1), leaf("ID", "b", 6, 1)]);
    let body = |max: usize| format!("check = \"lines\"\nkinds = [\"file\"]\nmax = {max}\nmessage = \"{{value}} over {{max}}\"\n");
    assert_eq!(reported(&body(2), "a.py", "x\n", tree()), vec!["3:1:3 over 2"]);
    assert!(reported(&body(3), "a.py", "x\n", tree()).is_empty());
}

#[test]
fn a_body_with_a_missing_or_negative_number_is_rejected() {
    assert!(
        failure("check = \"count\"\nkinds = [\"a\"]\ncounted = [\"b\"]\nmessage = \"m\"\n")
            .contains("max")
    );
    assert!(
        failure("check = \"depth\"\nkinds = [\"a\"]\nmax = -1\nmessage = \"m\"\n")
            .contains("out of range")
    );
    assert!(
        failure("check = \"count\"\nkinds = [\"a\"]\nmax = 1\nmessage = \"m\"\n")
            .contains("counted")
    );
    assert!(failure("check = \"text-pattern\"\ntarget = \"lines\"\npattern = \"a\"\nrequired = 3\nmessage = \"m\"\n").contains("wrong type"));
}

/// One literal per line, each under a node of the kind `parent`, through a wrapper when `wrapped`.
fn literals(lines: &[(&str, &str, bool)]) -> SyntaxNode {
    let statements = lines
        .iter()
        .enumerate()
        .map(|(index, (parent, value, wrapped))| {
            let line = index + 1;
            let literal = leaf("STRING", value, line, 3);
            let literal = if *wrapped {
                branch("wrap", vec![literal])
            } else {
                literal
            };
            branch(parent, vec![leaf("NAME", "f", line, 1), literal])
        })
        .collect();
    branch("file", statements)
}

const LITERAL: &str = "check = \"literal\"\nkinds = [\"STRING\"]\nignore = [\"skip\"]\nignore-contexts = [\"ctx\"]\nnot-enclosing-shape = [\"guarded\"]\nmin-length = 3\nmessage = \"{value} x{count}\"\n";

#[test]
fn a_literal_is_allowed_when_ignored_short_in_an_ignored_context_or_enclosed_by_a_listed_shape() {
    let tree = literals(&[
        ("guarded", "abc", true),
        ("ctx", "abc", false),
        ("other", "abc", true),
        ("other", "ab", false),
        ("other", "skip", false),
    ]);
    assert_eq!(reported(LITERAL, "a.py", "x", tree), vec!["3:3:abc x1"]);
}

#[test]
fn the_enclosing_node_of_a_literal_is_its_nearest_ancestor_with_more_than_one_child() {
    // The shape names the wrapper: the wrapper holds only the literal, so it does not enclose it.
    let wrapper = LITERAL.replace("[\"guarded\"]", "[\"wrap\"]");
    let tree = literals(&[("other", "abc", true), ("guarded", "abd", true)]);
    assert_eq!(
        reported(&wrapper, "a.py", "x", tree),
        vec!["1:3:abc x1", "2:3:abd x1"]
    );
}

#[test]
fn a_repeated_literal_is_reported_once_at_its_first_place_when_it_occurs_more_often_than_the_limit() {
    let tree = || {
        literals(&[
            ("other", "abc", false),
            ("guarded", "abc", true),
            ("other", "abc", true),
            ("other", "xyz", false),
        ])
    };
    let once = format!("{LITERAL}max-repeats = 1\n");
    assert_eq!(reported(&once, "a.py", "x", tree()), vec!["1:3:abc x2"]);
    let twice = format!("{LITERAL}max-repeats = 2\n");
    assert!(reported(&twice, "a.py", "x", tree()).is_empty());
}
