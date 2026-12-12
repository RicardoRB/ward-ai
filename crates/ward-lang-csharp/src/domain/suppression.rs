//! Drops the findings that a `#pragma warning disable` of the user hides, as the C# compiler does.
//! A rule is hidden from the pragma to the `restore` of the same id, or to the end of the file,
//! when the pragma names one of the analyzer ids the rule stands for. A pragma without an id list
//! disables, and a restore without one restores, every warning; a restore of one id ends the
//! region of that id only.

use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{FindingSuppression, SuppressionDeclared};

/// The analyzer ids that each C# rule stands for: the counterpart ids of the rule catalog in the
/// `dotnet-analyzers`, `dotnet-code-style` and `stylecop` tools.
const IDS: &[(&str, &[&str])] = &[
    ("abstract-class-public-constructor", &["CA1012"]),
    ("access-modifier-declared", &["IDE0040", "SA1400"]),
    ("accessible-field-name-pascal-case", &["SA1307"]),
    ("alias-using-last", &["SA1209"]),
    ("anonymous-method-delegate", &["SA1130"]),
    ("arithmetic-precedence", &["SA1407"]),
    ("attribute-list-split", &["SA1133"]),
    ("attribute-parentheses", &["SA1411"]),
    ("block-header-comment", &["SA1108"]),
    ("braces-required", &["IDE0011", "SA1503"]),
    ("certificate-revocation-check-disabled", &["CA5399", "CA5400"]),
    ("combined-field-declaration", &["SA1132"]),
    ("command-injection", &["CA3006"]),
    ("compound-assignment", &["IDE0054", "IDE0074"]),
    ("conditional-boolean-literals", &["IDE0075"]),
    ("conditional-precedence", &["SA1408"]),
    ("const-field-name-pascal-case", &["SA1303"]),
    ("constant-array-argument", &["CA1861"]),
    ("constant-on-left-of-comparison", &["SA1131"]),
    ("constructor-summary-standard-text", &["SA1642"]),
    ("copied-parameter-documentation", &["SA1625"]),
    ("cref-generic-braces", &["SA1654"]),
    ("debug-message-required", &["SA1405", "SA1406"]),
    ("declaration-modifier-order", &["SA1206"]),
    ("default-value-type-constructor", &["SA1129"]),
    ("delegate-parentheses", &["SA1410"]),
    ("destructor-summary-standard-text", &["SA1643"]),
    ("documentation-blank-line", &["SA1644"]),
    ("documentation-default-summary", &["SA1608"]),
    ("documentation-slashes-in-code", &["SA1626"]),
    ("documentation-summary-required", &["SA1604", "SA1605"]),
    ("documentation-summary-text-required", &["SA1606", "SA1607"]),
    ("documentation-text-capital-start", &["SA1628"]),
    ("documentation-text-letter-share", &["SA1631"]),
    ("documentation-text-minimum-length", &["SA1632"]),
    ("documentation-text-not-empty", &["SA1627"]),
    ("documentation-text-period-end", &["SA1629"]),
    ("documentation-text-whitespace", &["SA1630"]),
    ("documentation-valid-xml", &["SA1603"]),
    ("dsa-signature-algorithm", &["CA5384"]),
    ("element-documentation-required", &["SA1600"]),
    ("empty-finalizer-body", &["CA1821"]),
    ("empty-single-line-comment", &["SA1120"]),
    ("empty-string-comparison", &["CA1820"]),
    ("enum-member-documentation-required", &["SA1602"]),
    ("event-accessor-order", &["SA1213"]),
    ("extern-alias-name-lower-case", &["SA1301"]),
    ("field-initialized-to-default", &["CA1805"]),
    ("field-name-camel-case", &["SA1306"]),
    ("field-name-prefix", &["SA1308"]),
    ("field-name-underscore", &["SA1310"]),
    ("field-not-private", &["SA1401"]),
    ("field-underscore-prefix", &["SA1309"]),
    ("file-header-company-required", &["SA1640"]),
    ("file-header-copyright-element", &["SA1634"]),
    ("file-header-copyright-text-required", &["SA1635"]),
    ("file-header-file-attribute-required", &["SA1637"]),
    ("file-header-file-name-match", &["SA1638"]),
    ("file-header-required", &["SA1633"]),
    ("file-header-summary-required", &["SA1639"]),
    ("file-name-first-type", &["SA1649"]),
    ("file-scoped-namespace", &["IDE0161"]),
    ("general-exception-catch", &["CA1031"]),
    ("hard-coded-certificate", &["CA5403"]),
    ("hard-coded-encryption-key", &["CA5390"]),
    ("hard-coded-security-protocol", &["CA5386"]),
    ("hard-coded-ssl-protocols", &["CA5398"]),
    ("header-checking-disabled", &["CA5365"]),
    ("identifier-latin-letters", &["SA1317"]),
    ("identifier-underscore", &["CA1707"]),
    ("include-documentation-attributes", &["SA1647"]),
    ("inheritdoc-without-inheritance", &["SA1648"]),
    ("insecure-random", &["CA5394"]),
    ("interface-name-prefix", &["CA1715", "SA1302"]),
    ("interpolation-to-string", &["IDE0071"]),
    ("json-serializer-options-allocation", &["CA1869"]),
    ("ldap-injection", &["CA3005"]),
    ("literal-argument-name", &["CA1507", "IDE0280"]),
    ("literal-suffix-notation", &["SA1139"]),
    ("local-name-camel-case", &["SA1312"]),
    ("member-access-order", &["SA1202"]),
    ("member-kind-order", &["SA1201", "SA1203"]),
    ("method-complexity", &["CA1502"]),
    ("multiline-trailing-comma", &["SA1413"]),
    ("mutable-static-field-visible", &["CA2211"]),
    ("nan-equality-comparison", &["CA2242"]),
    ("negated-pattern-check", &["IDE0083"]),
    ("null-coalescing-expression", &["IDE0029", "IDE0030"]),
    ("null-guard-throw-helper", &["CA1510"]),
    ("null-propagation", &["IDE0031"]),
    ("nullable-shorthand", &["SA1125"]),
    ("obsolete-key-derivation", &["CA5373"]),
    ("one-class-per-file", &["SA1402"]),
    ("one-namespace-per-file", &["SA1403"]),
    ("parameter-documentation-name-required", &["SA1613"]),
    ("parameter-documentation-order", &["SA1612"]),
    ("parameter-documentation-required", &["SA1611"]),
    ("parameter-documentation-text-required", &["SA1614"]),
    ("parameter-name-camel-case", &["SA1313"]),
    ("partial-element-access", &["SA1205"]),
    ("partial-element-documentation-required", &["SA1601"]),
    ("partial-summary-single", &["SA1653"]),
    ("path-injection", &["CA3003"]),
    ("placeholder-documentation-element", &["SA1651"]),
    ("prefer-predefined-type", &["SA1121"]),
    ("property-accessor-order", &["SA1212"]),
    ("property-expression-body", &["IDE0025"]),
    ("property-summary-accessors", &["SA1623"]),
    ("property-summary-restricted-accessor", &["SA1624"]),
    ("property-value-documentation-required", &["SA1609"]),
    ("property-value-text-required", &["SA1610"]),
    ("protected-internal-order", &["SA1207"]),
    ("readonly-field-name-pascal-case", &["SA1304"]),
    ("readonly-field-order", &["SA1214"]),
    ("redundant-boolean-comparison", &["IDE0100"]),
    ("redundant-length-argument", &["CA1514"]),
    ("redundant-parentheses", &["SA1119"]),
    ("reference-equals-null", &["IDE0041"]),
    ("regex-injection", &["CA3012"]),
    ("region-directive", &["SA1109", "SA1123", "SA1124"]),
    ("request-validation-disabled", &["CA5363"]),
    ("reserved-exception-type", &["CA2201"]),
    ("rethrow-caught-variable", &["CA2200"]),
    ("return-documentation-required", &["SA1615"]),
    ("return-documentation-text-required", &["SA1616"]),
    ("schannel-strong-crypto-disabled", &["CA5361"]),
    ("self-assigned-member", &["CA2245"]),
    ("simple-using-statement", &["IDE0063"]),
    ("single-line-comment-spacing", &["SA1005"]),
    ("sql-injection", &["CA2100", "CA3001"]),
    ("stackalloc-in-loop", &["CA2014"]),
    ("static-member-order", &["SA1204"]),
    ("static-readonly-constant-field", &["CA1802"]),
    ("static-readonly-field-name-pascal-case", &["SA1311"]),
    ("static-using-before-namespace", &["SA1216"]),
    ("stray-semicolon-statement", &["SA1106"]),
    ("string-empty-literal", &["SA1122"]),
    ("suppression-justification", &["SA1404"]),
    ("system-using-first", &["SA1208"]),
    ("target-typed-new", &["IDE0090"]),
    ("thread-static-initializer", &["CA2019"]),
    ("thread-static-instance-field", &["CA2259"]),
    ("throw-in-finally", &["CA2219"]),
    ("tls-verification-disabled", &["CA5359"]),
    ("token-validation-disabled", &["CA5404"]),
    ("tuple-element-name-pascal-case", &["SA1316"]),
    ("tuple-element-names-required", &["SA1414"]),
    ("tuple-syntax", &["SA1141"]),
    ("type-name-pascal-case", &["SA1300"]),
    ("type-parameter-documentation-name-required", &["SA1621"]),
    ("type-parameter-documentation-order", &["SA1620"]),
    ("type-parameter-documentation-required", &["SA1618", "SA1619"]),
    ("type-parameter-documentation-text-required", &["SA1622"]),
    ("type-parameter-name-prefix", &["SA1314"]),
    ("unsealed-public-attribute", &["CA1813"]),
    ("untrusted-deserialization", &["CA2300", "CA2301", "CA2302", "CA2305", "CA2310", "CA2311", "CA2312", "CA2315", "CA2326", "CA2327", "CA2328", "CA2329", "CA2330"]),
    ("untrusted-redirect", &["CA3007"]),
    ("using-alias-alphabetical", &["SA1211"]),
    ("using-namespace-alphabetical", &["SA1210"]),
    ("using-outside-namespace", &["IDE0065", "SA1200"]),
    ("using-static-alphabetical", &["SA1217"]),
    ("utf8-string-literal", &["IDE0230"]),
    ("virtual-event-field", &["CA1070"]),
    ("visible-instance-field", &["CA1051"]),
    ("visible-platform-invoke", &["CA1401"]),
    ("void-return-documented", &["SA1617"]),
    ("weak-pbkdf2-hash", &["CA5379"]),
    ("weak-pbkdf2-iterations", &["CA5387"]),
    ("weak-tls-protocol", &["CA5364", "CA5397"]),
    ("xml-external-entities", &["CA3075"]),
    ("xpath-injection", &["CA3008"]),
    ("xslt-script-enabled", &["CA3076"]),
    ("zero-length-array-allocation", &["CA1825"]),
];

/// The analyzer ids of a rule, empty for a rule that follows none.
#[must_use]
pub fn analyzer_ids(rule_id: &str) -> &'static [&'static str] {
    rule_id
        .strip_prefix("ward:csharp/")
        .and_then(|name| IDS.iter().find(|(rule, _)| *rule == name))
        .map_or(&[], |(_, ids)| ids)
}

/// One pragma: where it starts (in UTF-16 units, as Java's matcher counts), whether it disables,
/// and its ids (empty means all warnings).
struct Event {
    offset: usize,
    disable: bool,
    ids: HashSet<String>,
}

/// The `#pragma warning` suppressions of C# files.
#[derive(Debug, Default, Clone, Copy)]
pub struct CSharpSuppression;

impl FindingSuppression for CSharpSuppression {
    fn read(&self, unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(Pragmas(events(unit.text())))
    }
}

struct Pragmas(Vec<Event>);

impl SuppressionDeclared for Pragmas {
    fn hides(&self, rule_id: &str, span: &Span) -> bool {
        let mapped = analyzer_ids(rule_id);
        if mapped.is_empty() {
            return false;
        }
        let mut all = false;
        let mut own: HashMap<&str, bool> = HashMap::new();
        for event in self.0.iter().take_while(|e| e.offset <= span.start_offset()) {
            if event.ids.is_empty() {
                all = event.disable;
                own.clear();
            } else {
                own.extend(event.ids.iter().map(|id| (id.as_str(), event.disable)));
            }
        }
        mapped.iter().any(|id| own.get(id).copied().unwrap_or(all))
    }
}

fn events(text: &str) -> Vec<Event> {
    let mut found = Vec::new();
    let mut offset = 0;
    for line in text.split('\n') {
        if let Some((disable, rest)) = pragma(line.strip_suffix('\r').unwrap_or(line)) {
            found.push(Event {
                offset,
                disable,
                ids: ids(rest),
            });
        }
        offset += line.encode_utf16().count() + 1;
    }
    found
}

/// `#pragma warning disable|restore <rest>` with blanks and tabs between the words.
fn pragma(line: &str) -> Option<(bool, &str)> {
    let blank = |c: char| c == ' ' || c == '\t';
    let rest = line.trim_start_matches(blank).strip_prefix('#')?;
    let rest = rest.trim_start_matches(blank).strip_prefix("pragma")?;
    let word = |rest: &'_ str, w: &str| -> Option<usize> {
        let after = rest.trim_start_matches(blank);
        (after.len() < rest.len() && after.starts_with(w)).then(|| rest.len() - after.len() + w.len())
    };
    let rest = &rest[word(rest, "warning")?..];
    let (disable, size) = match (word(rest, "disable"), word(rest, "restore")) {
        (Some(size), _) => (true, size),
        (_, Some(size)) => (false, size),
        _ => return None,
    };
    let rest = &rest[size..];
    let boundary = rest.chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_');
    boundary.then_some((disable, rest))
}

/// The comma-separated ids of a pragma, without its comments.
fn ids(list: &str) -> HashSet<String> {
    let mut plain = String::new();
    let mut rest = list;
    while let Some(at) = rest.find('/') {
        plain.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("//") {
            rest = "";
            break;
        }
        match tail.strip_prefix("/*").and_then(|t| t.find("*/").map(|end| &t[end + 2..])) {
            Some(after) => rest = after,
            None => {
                plain.push('/');
                rest = &tail[1..];
            }
        }
    }
    plain.push_str(rest);
    plain
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span_at(offset: usize) -> Span {
        Span::new(1, 1, 1, 1, offset, offset).expect("span")
    }

    #[test]
    fn a_pragma_hides_its_rule_until_the_restore_of_its_id() {
        let text = "a\n#pragma warning disable SA1401, SA1133 // why\nb\n  # pragma\twarning restore SA1401\nc";
        let pragmas = Pragmas(events(text));
        let rule = "ward:csharp/field-not-private";
        assert!(!pragmas.hides(rule, &span_at(0)));
        assert!(pragmas.hides(rule, &span_at(49)));
        assert!(!pragmas.hides(rule, &span_at(text.len())));
        assert!(pragmas.hides("ward:csharp/attribute-list-split", &span_at(text.len())));
        assert!(!pragmas.hides("ward:csharp/sql-injection", &span_at(49)));
    }

    #[test]
    fn a_pragma_without_ids_disables_every_warning_and_comments_are_no_ids() {
        let text = "#pragma warning disable /* all */\nx\n#pragma warning disables\n#pragma warning restore";
        let pragmas = Pragmas(events(text));
        assert!(pragmas.hides("ward:csharp/region-directive", &span_at(36)));
        assert!(!pragmas.hides("ward:csharp/region-directive", &span_at(text.len())));
        assert_eq!(events(text).len(), 2);
        assert!(ids("A /* x */, B // C").contains("B"));
    }
}
