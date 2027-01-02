//! The array sort and catch callback checks over the native type facts, so that what they are
//! given is what the resolver answers.
use crate::scenarios::{LIB, TypeProject, UNIT, project};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, visits};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::symbols::array_sort::ArraySortCompareCheck;
use ward_lang_node::domain::checks::symbols::catch_variable::UnknownCatchVariableCheck;
use ward_lang_node::domain::scopes::NodeScopes;

const LIBRARY: &str = "interface Array<T> { length: number; map<U>(callback: (value: T) => U): U[]; [n: number]: T; }
interface PromiseLike<T> { then(onfulfilled: (value: T) => void, onrejected?: (reason: any) => void): PromiseLike<T>; }
interface Promise<T> { then(onfulfilled: (value: T) => void): Promise<T>; catch(onrejected: (reason: any) => void): Promise<T>; }
interface String { length: number; split(separator: string): string[]; }
interface Number { toFixed(): string; }
";

/// The unit importing from a module that declares `DECLARED`.
fn facts_project(unit: &str, declared: &str) -> TypeProject {
    project(unit).file(&format!("{LIB}lib.es5.d.ts"), LIBRARY).file("src/source.ts", declared)
}

/// The lines `check` reports in `unit`, with the facts the resolver gives.
fn lines(check: &dyn RuleCheck, unit: &str, declared: &str) -> Vec<usize> {
    let project = facts_project(unit, declared);
    let source = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, unit).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&source).tree;
    let spans: Vec<Span> = visits(&tree, &|kind| kind == "singleExpression").into_iter().map(|visit| visit.node.span).collect();
    let kinds: BTreeSet<FactKind> = [FactKind::Type].into();
    let facts = project.facts().facts_in(&source, Some(&tree), &spans, &kinds);
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(none));
    let view = ScopeView::new(analysis.analyze(&source, &tree), analysis);
    let views = UnitViews { scopes: Some(view), flow: None, ..UnitViews::default() };
    let found = check.matches_typed_viewed(&tree, &source, &facts, &views);
    found.iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

const SOURCE: &str = "export declare function totals(): number[];
export declare function names(): string[];
export declare function request(): Promise<string>;
export declare function thenable(): PromiseLike<string>;
export interface Schema { catch(handler: (context: string) => void): Schema; then(a: () => void, b: (context: string) => void): void; }
export declare function schema(): Schema;
";

#[test]
fn a_sort_is_reported_when_the_resolved_elements_are_no_strings_and_not_when_they_are_strings() {
    let unit = "import { totals, names } from './source';\ntotals().sort();\nnames().sort();\nconst held = totals();\nheld.toSorted();\nconst words = names();\nwords.sort();\n";
    assert_eq!(lines(&ArraySortCompareCheck("m".to_owned()), unit, SOURCE), vec![2, 5]);
}

#[test]
fn a_catch_is_reported_on_a_resolved_promise_and_not_on_another_type_with_the_same_member() {
    let unit = "import { request, schema, thenable } from './source';\nrequest().catch((e) => e);\nrequest().then(done, (e) => e);\nschema().catch((c) => c);\nschema().then(done, (c) => c);\nthenable().then(done, (e) => e);\n";
    assert_eq!(lines(&UnknownCatchVariableCheck::new("m".to_owned()).expect("check"), unit, SOURCE), vec![2, 3, 6]);
}
