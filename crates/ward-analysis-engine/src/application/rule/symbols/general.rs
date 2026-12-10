//! The general architecture rules of `ward-architecture.toml`, as 0.12.x's
//! `DependencyArchitectureRule`, `NamingArchitectureRule` and `LocationArchitectureRule` report
//! them, and the rules that cannot be evaluated (`ArchitectureRuleCheck`).

use crate::domain::rule::architecture::{self, ArchitectureRule, ConstraintKind, ConstraintValue, DEPENDENCIES, LOCATION, NAMING};
use crate::domain::rule::{exclude_glob, RuleDefinition, RuleExecutionError};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, DependencyEdge, FileSummary, FindingDetail, Reference, SourceUnit};

fn is_qualified(specifier: &str) -> bool {
    specifier.starts_with("fqn:") || specifier.starts_with("wild:")
}

/// Whether a qualified-name candidate of a JVM summarizer names a type the project declares: a
/// prefix of the name is a declared type, or its first segment is one of the file's package or
/// on-demand imports. The JVM resolver keeps one edge for each pair of files, so the edges cannot
/// tell.
fn names_project_type(summary: &FileSummary, specifier: &str, declared: &HashSet<&str>) -> bool {
    let value = specifier.split_once(':').map_or(specifier, |(_, value)| value);
    let name = value.split_once('=').map_or(value, |(_, name)| name);
    let segments: Vec<&str> = name.split('.').collect();
    let mut owners = summary.imports.iter().filter_map(|import| import.specifier.strip_prefix("package:").or_else(|| import.specifier.strip_prefix("on-demand:")));
    (2..=segments.len()).any(|count| declared.contains(segments[..count].join(".").as_str())) || declared.contains(segments[0]) || owners.any(|owner| declared.contains(format!("{owner}.{}", segments[0]).as_str()))
}

/// What the general rules read of a run: the source files with their language, the files that have
/// a summary, the edges between them and the imports no edge resolves.
pub(super) struct ProjectView<'a> {
    sources: BTreeMap<&'a str, AnalysisLanguage>,
    summarized: BTreeSet<&'a str>,
    edges: &'a [DependencyEdge],
    unresolved: BTreeMap<&'a str, Vec<&'a Reference>>,
}

impl<'a> ProjectView<'a> {
    pub(super) fn new(units: &'a [SourceUnit], summaries: &'a BTreeMap<String, FileSummary>, edges: &'a [DependencyEdge]) -> Self {
        let sources = units.iter().filter(|unit| unit.language() != AnalysisLanguage::OpenApi).map(|unit| (unit.path(), unit.language())).collect();
        let resolved: HashSet<&Reference> = edges.iter().map(|edge| &edge.reference).collect();
        let declared: HashSet<&str> = summaries.values().flat_map(|summary| summary.declared.iter().map(|symbol| symbol.name.as_str())).collect();
        let is_resolved = |summary: &FileSummary, import: &Reference| resolved.contains(import) || (is_qualified(&import.specifier) && names_project_type(summary, &import.specifier, &declared));
        let unresolved = summaries.iter().map(|(path, summary)| (path.as_str(), summary.imports.iter().filter(|import| !is_resolved(summary, import)).collect())).collect();
        Self { sources, summarized: summaries.keys().map(String::as_str).collect(), edges, unresolved }
    }
}

/// Whether `rule` is one of the general architecture rules.
pub(super) fn is_rule(rule: &RuleDefinition) -> bool {
    [DEPENDENCIES, NAMING, LOCATION].contains(&rule.id())
}

/// The findings of the architecture rules in `rule`'s body that its id reports.
pub(super) fn findings(rule: &RuleDefinition, project: &ProjectView) -> Vec<AnalysisFinding> {
    let own: Vec<ArchitectureRule> = architecture::decode(rule.body()).into_iter().filter(|each| each.kind.rule_id() == rule.id()).collect();
    let matches: Vec<(String, (usize, usize), String)> = own.iter().flat_map(|each| matches(each, project)).collect();
    matches
        .into_iter()
        .filter_map(|(file, at, message)| AnalysisFinding::new(FindingDetail { rule_id: rule.id().to_owned(), severity: rule.severity(), message }, Some(file), Some(at)).ok())
        .collect()
}

/// Why the architecture rules in `rule`'s body cannot be evaluated: one selects no file, or a file
/// it relates has no dependency edges in this run.
pub(super) fn errors(rule: &RuleDefinition, project: &ProjectView) -> Vec<RuleExecutionError> {
    architecture::decode(rule.body()).iter().filter_map(|each| error(each, project)).collect()
}

fn matches(rule: &ArchitectureRule, project: &ProjectView) -> Vec<(String, (usize, usize), String)> {
    match (&rule.value, rule.kind) {
        (ConstraintValue::FileName(glob), _) => naming(rule, glob, project),
        (ConstraintValue::Target(target), ConstraintKind::MustBeIn) => {
            selected(rule, project).filter(|path| !target.matches(path)).map(|path| (path.to_owned(), (1, 1), rule.message(&format!("{path} is not in the expected location")))).collect()
        }
        (ConstraintValue::Target(_), _) => dependencies(rule, project),
    }
}

fn selected<'a>(rule: &'a ArchitectureRule, project: &'a ProjectView) -> impl Iterator<Item = &'a str> {
    project.sources.keys().copied().filter(|path| rule.select.matches(path))
}

fn naming(rule: &ArchitectureRule, glob: &str, project: &ProjectView) -> Vec<(String, (usize, usize), String)> {
    let Ok(name) = exclude_glob(glob) else { return Vec::new() };
    selected(rule, project)
        .filter(|path| !name.is_match(path.rsplit('/').next().unwrap_or(path)))
        .map(|path| (path.to_owned(), (1, 1), rule.message(&format!("{path} does not match the name {glob}"))))
        .collect()
}

fn dependencies(rule: &ArchitectureRule, project: &ProjectView) -> Vec<(String, (usize, usize), String)> {
    let Some(target) = rule.target() else { return Vec::new() };
    let (from_in, to_in) = (|edge: &DependencyEdge| rule.select.matches(&edge.from), |edge: &DependencyEdge| rule.select.matches(&edge.to));
    let mut found: Vec<(String, (usize, usize), String)> = project
        .edges
        .iter()
        .filter_map(|edge| {
            let problem = match rule.kind {
                ConstraintKind::MustNotDependOn => (from_in(edge) && target.matches(&edge.to)).then(|| format!("{} must not depend on {}", edge.from, edge.to)),
                ConstraintKind::MayOnlyDependOn => (from_in(edge) && !to_in(edge) && !target.matches(&edge.to)).then(|| format!("{} may not depend on {}", edge.from, edge.to)),
                _ => (to_in(edge) && !from_in(edge) && !target.matches(&edge.from)).then(|| format!("{} may not be accessed by {}", edge.to, edge.from)),
            } ?;
            Some((edge.from.clone(), (edge.reference.span.start_line(), edge.reference.span.start_column()), rule.message(&problem)))
        })
        .collect();
    if !target.external.is_empty() {
        let mut seen = HashSet::new();
        for (file, references) in project.unresolved.iter().filter(|(file, _)| rule.select.matches(file)) {
            for reference in references {
                let name = imported_name(&reference.specifier).filter(|name| target.matches_external(name));
                if let Some(name) = name.filter(|name| seen.insert(((*file).to_owned(), reference.span.start_line(), reference.span.start_column(), name.clone()))) {
                    found.push(((*file).to_owned(), (reference.span.start_line(), reference.span.start_column()), rule.message(&format!("{file} must not depend on {name}"))));
                }
            }
        }
    }
    found
}

fn error(rule: &ArchitectureRule, project: &ProjectView) -> Option<RuleExecutionError> {
    let failure = |reason: String| RuleExecutionError { rule_id: Some(rule.kind.rule_id().to_owned()), path: None, reason };
    let files: Vec<&str> = selected(rule, project).collect();
    if files.is_empty() {
        return (!rule.allow_empty).then(|| failure(format!("rule '{}' selects no file", rule.name)));
    }
    let target = rule.target().filter(|_| rule.kind.reads_edges())?;
    let related = files.into_iter().chain(project.sources.keys().copied().filter(|path| target.matches(path)));
    let missing = related.into_iter().find(|path| !project.summarized.contains(path))?;
    let language = format!("{:?}", project.sources[missing]).to_uppercase();
    Some(failure(format!("rule '{}' cannot be evaluated: the run has no dependency edges for {language} files ({missing})", rule.name)))
}

/// The package or module an import specifier names, as the summarizers spell them; none for a
/// relative import.
// shortcut: the engine knows the spellings of the language summarizers, as 0.12.x's ImportedName
// does; move this behind FileSummarizer when a second reader of the names appears.
fn imported_name(specifier: &str) -> Option<String> {
    if let Some(rest) = specifier.strip_prefix("from:0:") {
        return Some(rest.split_once(':').map_or_else(|| rest.to_owned(), |(module, name)| format!("{module}.{name}")));
    }
    if let Some(rest) = specifier.strip_prefix("wild:") {
        return rest.split_once('=').map(|(package, name)| format!("{package}.{name}"));
    }
    let prefix = ["fqn:", "import:", "on-demand:", "static:", "type:", "require:", "dynamic:", "abs:", "module:"].into_iter().find(|prefix| specifier.starts_with(prefix))?;
    let name = &specifier[prefix.len()..];
    (!name.is_empty() && !name.starts_with('.') && !name.starts_with('/')).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rule::architecture::ArchitectureSelector;
    use crate::domain::rule::RuleCapability;
    use ward_analysis_api::domain::ir::{AnalysisSeverity, Span};

    fn reference(specifier: &str, line: usize) -> Reference {
        Reference { specifier: specifier.to_owned(), span: Span::new(line, 1, line, 2, 0, 1).expect("span"), type_checking: false }
    }

    fn select(directories: &[&str]) -> ArchitectureSelector {
        ArchitectureSelector::new(Vec::new(), directories.iter().map(|d| (*d).to_owned()).collect(), Vec::new(), Vec::new()).unwrap()
    }

    fn rule(kind: ConstraintKind, value: ConstraintValue) -> ArchitectureRule {
        ArchitectureRule { name: "r".to_owned(), select: select(&["domain"]), kind, value, because: "why".to_owned(), allow_empty: false }
    }

    fn run(rules: &[ArchitectureRule], units: &[SourceUnit], summaries: &BTreeMap<String, FileSummary>, edges: &[DependencyEdge]) -> (Vec<String>, Vec<String>) {
        let project = ProjectView::new(units, summaries, edges);
        let body = architecture::encode(rules);
        let ids = [DEPENDENCIES, NAMING, LOCATION];
        let definitions: Vec<RuleDefinition> = ids.iter().map(|id| RuleDefinition::new(id, [AnalysisLanguage::Java, AnalysisLanguage::Python], RuleCapability::Scopes, AnalysisSeverity::Error, body.clone()).unwrap()).collect();
        let found = definitions.iter().flat_map(|d| findings(d, &project)).map(|f| format!("{}:{} {}", f.file().unwrap_or(""), f.line().unwrap_or(0), f.message())).collect();
        let failed = errors(&definitions[0], &project).into_iter().map(|e| e.reason).collect();
        (found, failed)
    }

    fn unit(path: &str) -> SourceUnit {
        SourceUnit::new(path, AnalysisLanguage::Java, "class A {}").unwrap()
    }

    #[test]
    fn dependency_constraints_report_the_edge_at_the_import() {
        let units = [unit("shop/domain/Order.java"), unit("shop/infrastructure/Db.java"), unit("shop/web/Api.java")];
        let summaries: BTreeMap<String, FileSummary> = units.iter().map(|u| (u.path().to_owned(), FileSummary::declarations(u.path(), Vec::new(), vec![reference("import:org.springframework.web.Bean", 4)], Vec::new()))).collect();
        let edge = |from: &str, to: &str| DependencyEdge { from: from.to_owned(), to: to.to_owned(), reference: reference(&format!("import:{to}"), 3) };
        let edges = [edge("shop/domain/Order.java", "shop/infrastructure/Db.java"), edge("shop/web/Api.java", "shop/domain/Order.java")];
        let forbidden = ArchitectureSelector::new(Vec::new(), vec!["infrastructure".to_owned()], Vec::new(), vec!["org.springframework".to_owned()]).unwrap();
        let (found, failed) = run(&[rule(ConstraintKind::MustNotDependOn, ConstraintValue::Target(forbidden))], &units, &summaries, &edges);
        assert_eq!(found, ["shop/domain/Order.java:3 r: shop/domain/Order.java must not depend on shop/infrastructure/Db.java, because why", "shop/domain/Order.java:4 r: shop/domain/Order.java must not depend on org.springframework.web.Bean, because why"]);
        assert!(failed.is_empty(), "{failed:?}");
        let (accessed, _) = run(&[rule(ConstraintKind::OnlyAccessedBy, ConstraintValue::Target(select(&["infrastructure"])))], &units, &summaries, &edges);
        assert_eq!(accessed, ["shop/web/Api.java:3 r: shop/domain/Order.java may not be accessed by shop/web/Api.java, because why"]);
        let (outside, _) = run(&[rule(ConstraintKind::MayOnlyDependOn, ConstraintValue::Target(select(&["web"])))], &units, &summaries, &edges);
        assert_eq!(outside, ["shop/domain/Order.java:3 r: shop/domain/Order.java may not depend on shop/infrastructure/Db.java, because why"]);
    }

    #[test]
    fn naming_and_location_report_the_first_line_of_each_file() {
        let units = [unit("shop/domain/Order.java"), unit("shop/domain/OrderService.java")];
        let (found, _) = run(&[rule(ConstraintKind::FileName, ConstraintValue::FileName("*Service.java".to_owned())), rule(ConstraintKind::MustBeIn, ConstraintValue::Target(select(&["shop"])))], &units, &BTreeMap::new(), &[]);
        assert_eq!(found, ["shop/domain/Order.java:1 r: shop/domain/Order.java does not match the name *Service.java, because why"]);
    }

    #[test]
    fn a_rule_that_selects_nothing_or_has_no_edges_cannot_be_evaluated() {
        let units = [unit("shop/domain/Order.java")];
        let none = rule(ConstraintKind::FileName, ConstraintValue::FileName("*.java".to_owned()));
        let (_, failed) = run(&[ArchitectureRule { select: select(&["absent"]), ..none.clone() }], &units, &BTreeMap::new(), &[]);
        assert_eq!(failed, ["rule 'r' selects no file"]);
        let (_, allowed) = run(&[ArchitectureRule { select: select(&["absent"]), allow_empty: true, ..none }], &units, &BTreeMap::new(), &[]);
        assert!(allowed.is_empty());
        let (_, failed) = run(&[rule(ConstraintKind::MustNotDependOn, ConstraintValue::Target(select(&["infrastructure"])))], &units, &BTreeMap::new(), &[]);
        assert_eq!(failed, ["rule 'r' cannot be evaluated: the run has no dependency edges for JAVA files (shop/domain/Order.java)"]);
    }

    #[test]
    fn imported_names_drop_the_summarizer_prefix_and_relative_imports() {
        assert_eq!(imported_name("from:0:django.db:models").as_deref(), Some("django.db.models"));
        assert_eq!(imported_name("require:lodash").as_deref(), Some("lodash"));
        assert_eq!(imported_name("import:./local"), None);
        assert_eq!(imported_name("other:x"), None);
    }
}
