//! The architecture rules of a `ward` check, over the dependency edges of the project: layer
//! boundaries (`layers`), cycles between the slices under roots (`cycles`) and modules that must not
//! depend on each other (`independence`), as 0.12.x's graph rules report them.

use crate::domain::graph::find_cycles;
use crate::domain::rule::RuleDefinition;
use ward_analysis_api::domain::ir::{AnalysisFinding, DependencyEdge, FindingDetail, FlowStep, Span};

pub const LAYERS: &str = "ward:architecture/layers";
pub const CYCLES: &str = "ward:architecture/cycles";
pub const INDEPENDENCE: &str = "ward:architecture/independence";
const NAMES: char = ',';
const TABLES: char = ';';
const ARROW: char = '>';

/// Whether `rule` is one of the architecture rules a check builds from its tables.
pub(super) fn is_rule(rule: &RuleDefinition) -> bool {
    [LAYERS, CYCLES, INDEPENDENCE].contains(&rule.id())
}

/// The findings of `rule` among `edges`.
pub(super) fn findings(rule: &RuleDefinition, edges: &[DependencyEdge]) -> Vec<AnalysisFinding> {
    let body = rule.body();
    match rule.id() {
        LAYERS => layers(rule, &boundaries(body), edges),
        CYCLES => cycles(rule, &names(body), edges),
        _ => independence(rule, &body.split(TABLES).map(names).collect::<Vec<_>>(), edges),
    }
}

/// The body of the layer rule: `from,from>forbidden,forbidden`, one boundary per `;`.
#[must_use]
pub fn layers_body(boundaries: &[(Vec<String>, Vec<String>)]) -> String {
    boundaries.iter().map(|(from, forbidden)| format!("{}{ARROW}{}", from.join(","), forbidden.join(","))).collect::<Vec<_>>().join(";")
}

/// The body of the independence rule: the modules of each table, one table per `;`.
#[must_use]
pub fn tables_body(tables: &[Vec<String>]) -> String {
    tables.iter().map(|modules| modules.join(",")).collect::<Vec<_>>().join(";")
}

fn names(text: &str) -> Vec<String> {
    if text.is_empty() { Vec::new() } else { text.split(NAMES).map(str::to_owned).collect() }
}

fn boundaries(body: &str) -> Vec<(Vec<String>, Vec<String>)> {
    body.split(TABLES).filter_map(|text| text.split_once(ARROW)).map(|(from, forbidden)| (names(from), names(forbidden))).collect()
}

fn finding(rule: &RuleDefinition, file: &str, span: Span, message: String) -> Option<AnalysisFinding> {
    let detail = FindingDetail { rule_id: rule.id().to_owned(), severity: rule.severity(), message };
    AnalysisFinding::new(detail, Some(file.to_owned()), Some((span.start_line(), span.start_column()))).ok()
}

fn layers(rule: &RuleDefinition, boundaries: &[(Vec<String>, Vec<String>)], edges: &[DependencyEdge]) -> Vec<AnalysisFinding> {
    let first = |path: &str, layers: &[String]| layers.iter().find(|layer| in_layer(path, layer)).cloned();
    edges
        .iter()
        .filter(|edge| !is_test_source(&edge.from))
        .flat_map(|edge| {
            boundaries.iter().filter_map(move |(from, forbidden)| {
                let (source, target) = (first(&edge.from, from)?, first(&edge.to, forbidden)?);
                finding(rule, &edge.from, edge.reference.span, format!("Layer {source} must not depend on {target}: {}", edge.to))
            })
        })
        .collect()
}

/// Whether a folder of `path`, not its file name, is `layer`; Swift folders compare without case.
fn in_layer(path: &str, layer: &str) -> bool {
    let fold = path.ends_with(".swift");
    let segments: Vec<&str> = path.split('/').collect();
    segments[..segments.len() - 1].iter().any(|segment| if fold { segment.eq_ignore_ascii_case(layer) } else { *segment == layer })
}

fn is_test_source(path: &str) -> bool {
    let rooted = format!("/{path}");
    ((path.ends_with(".java") || path.ends_with(".kt")) && rooted.contains("/src/test/")) || (path.ends_with(".swift") && rooted.contains("/Tests/"))
}

fn cycles(rule: &RuleDefinition, roots: &[String], edges: &[DependencyEdge]) -> Vec<AnalysisFinding> {
    let mut roots = roots.to_vec();
    roots.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let slice_of = |path: &str| {
        let root = roots.iter().find(|root| *root == "." || path.starts_with(&format!("{root}/")))?;
        let rest = if root == "." { path } else { &path[root.len() + 1..] };
        rest.split_once('/').map(|(slice, _)| slice.to_owned())
    };
    find_cycles(edges, slice_of)
        .iter()
        .filter_map(|cycle| {
            let first = cycle.edges.first()?;
            let steps = cycle.edges.iter().enumerate().map(|(index, edge)| FlowStep { span: edge.reference.span, message: format!("{} depends on {}", cycle.slices[index], cycle.slices[index + 1]), file: Some(edge.from.clone()) }).collect();
            Some(finding(rule, &first.from, first.reference.span, format!("slices form a cycle: {}", cycle.slices.join(" -> ")))?.with_flow(steps, None, Vec::new()))
        })
        .collect()
}

fn independence(rule: &RuleDefinition, tables: &[Vec<String>], edges: &[DependencyEdge]) -> Vec<AnalysisFinding> {
    let module_of = |path: &str, modules: &[String]| modules.iter().filter(|module| path.starts_with(&format!("{module}/"))).max_by_key(|module| module.len()).cloned();
    edges
        .iter()
        .flat_map(|edge| {
            tables.iter().filter_map(move |modules| {
                let (from, to) = (module_of(&edge.from, modules)?, module_of(&edge.to, modules)?);
                (from != to).then(|| finding(rule, &edge.from, edge.reference.span, format!("{from} must not depend on {to}")))?
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, Reference};
    use crate::domain::rule::RuleCapability;

    fn edge(from: &str, to: &str, line: usize) -> DependencyEdge {
        let span = Span::new(line, 1, line, 2, 0, 1).expect("span");
        DependencyEdge { from: from.to_owned(), to: to.to_owned(), reference: Reference { specifier: to.to_owned(), span, type_checking: false } }
    }

    fn run(id: &str, body: &str, edges: &[DependencyEdge]) -> Vec<AnalysisFinding> {
        let rule = RuleDefinition::new(id, [AnalysisLanguage::Java, AnalysisLanguage::Python], RuleCapability::Scopes, AnalysisSeverity::Error, body).expect("rule");
        findings(&rule, edges)
    }

    fn messages(found: &[AnalysisFinding]) -> Vec<&str> {
        found.iter().map(AnalysisFinding::message).collect()
    }

    #[test]
    fn layers_report_each_broken_boundary_in_folders_but_not_file_names_or_tests() {
        let body = layers_body(&[(vec!["domain".to_owned()], vec!["infrastructure".to_owned()])]);
        let found = run(LAYERS, &body, &[edge("shop/domain/Order.java", "shop/infrastructure/Db.java", 3)]);
        assert_eq!(messages(&found), ["Layer domain must not depend on infrastructure: shop/infrastructure/Db.java"]);
        assert_eq!((found[0].file(), found[0].line()), (Some("shop/domain/Order.java"), Some(3)));
        let quiet = [
            edge("shop/infrastructure/Db.java", "shop/domain/Order.java", 1),
            edge("pkg/domain.ts", "pkg/infrastructure/Db.ts", 1),
            edge("App/Domain/Order.ts", "App/Infrastructure/Db.ts", 1),
            edge("src/test/java/shop/domain/OrderTest.java", "shop/infrastructure/Db.java", 1),
            edge("Tests/domain/T.swift", "infrastructure/Db.swift", 1),
        ];
        assert!(run(LAYERS, &body, &quiet).is_empty());
        assert_eq!(run(LAYERS, &body, &[edge("App/Domain/Order.swift", "App/Infrastructure/Db.swift", 2)]).len(), 1);
        let two = layers_body(&[(vec!["domain".to_owned()], vec!["infrastructure".to_owned()]), (vec!["domain".to_owned()], vec!["infrastructure".to_owned(), "adapter".to_owned()])]);
        assert_eq!(run(LAYERS, &two, &[edge("a/domain/X.py", "a/infrastructure/Y.py", 1)]).len(), 2);
    }

    #[test]
    fn cycles_report_one_ring_between_slices_with_its_steps() {
        let root = "src/main/java/com/acme";
        let found = run(CYCLES, root, &[edge(&format!("{root}/orders/Order.java"), &format!("{root}/billing/Invoice.java"), 3), edge(&format!("{root}/billing/Invoice.java"), &format!("{root}/orders/Order.java"), 5)]);
        assert_eq!(messages(&found), ["slices form a cycle: billing -> orders -> billing"]);
        assert_eq!(found[0].file(), Some(format!("{root}/billing/Invoice.java").as_str()));
        assert_eq!(found[0].path().iter().map(|step| step.message.as_str()).collect::<Vec<_>>(), ["billing depends on orders", "orders depends on billing"]);
        assert!(run(CYCLES, root, &[edge(&format!("{root}/orders/A.java"), &format!("{root}/orders/sub/B.java"), 1), edge(&format!("{root}/orders/sub/B.java"), &format!("{root}/orders/A.java"), 1)]).is_empty());
        assert!(run(CYCLES, "src", &[edge("src/index.ts", "src/orders/a.ts", 1), edge("src/orders/a.ts", "src/index.ts", 1)]).is_empty());
    }

    #[test]
    fn independence_reports_imports_between_listed_modules_by_the_longest_match() {
        let found = run(INDEPENDENCE, "shop/orders,shop/billing", &[edge("shop/orders/Order.java", "shop/billing/Invoice.java", 7)]);
        assert_eq!((messages(&found), found[0].line()), (vec!["shop/orders must not depend on shop/billing"], Some(7)));
        let quiet = [edge("shop/orders/Order.java", "shop/common/Money.java", 1), edge("shop/ordersLegacy/Old.java", "shop/billing/Invoice.java", 1)];
        assert!(run(INDEPENDENCE, "shop/orders,shop/billing", &quiet).is_empty());
        let nested = run(INDEPENDENCE, &tables_body(&[vec!["shop".to_owned(), "shop/orders/core".to_owned(), "shop/billing".to_owned()]]), &[edge("shop/orders/core/A.java", "shop/billing/B.java", 1)]);
        assert_eq!(messages(&nested), ["shop/orders/core must not depend on shop/billing"]);
    }
}
