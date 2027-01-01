//! The missing switch default check with the facts that the native resolver gives, not with facts
//! written by hand.

use super::scenarios::{NodeFrontend, TypeProject, UNIT, project};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, visits};
use ward_lang_node::domain::checks::switch_default::SwitchDefaultCheck;
use ward_lang_node::domain::scopes::NodeScopes;

const SHARED: &str = "src/shared.ts";

/// The lines of the switches the check reports in `unit`, beside the declarations it imports.
fn reported(unit: &str) -> Vec<usize> {
    let shared = "export enum Color { Red, Green }\nexport type Side = 'left' | 'right';\n\
                  export type Shape = { kind: 'circle'; r: number } | { kind: 'square'; s: number };\n\
                  export interface Box { size: number }\nexport declare function side(): Side;\n";
    lines(&project(unit).file(SHARED, shared), unit)
}

fn lines(project: &TypeProject, text: &str) -> Vec<usize> {
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, text).expect("a valid unit");
    let tree = NodeFrontend.parse(&unit).tree;
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(none));
    let views = UnitViews { scopes: Some(ScopeView::new(analysis.analyze(&unit, &tree), analysis)), ..UnitViews::default() };
    let check = SwitchDefaultCheck::typed("m".to_owned());
    let spans: Vec<Span> = visits(&tree, &|kind| kind == "singleExpression").into_iter().map(|visit| visit.node.span).collect();
    let facts = project.facts().facts_of(&unit, &spans, &check.needs().facts);
    check.matches_typed_viewed(&tree, &unit, &facts, &views).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

#[test]
fn a_switch_that_leaves_out_a_member_of_an_imported_type_is_reported() {
    let unit = "import { Color, Side, Shape, side } from './shared';\n\
                export function a(c: Color) { switch (c) { case Color.Red: return 1; } }\n\
                export function b() { switch (side()) { case 'left': return 1; } }\n\
                export function d(s: Shape) { switch (s.kind) { case 'circle': return 1; } }\n\
                export function e(s: Side | null) { switch (s) { case 'left': case 'right': return 1; } }\n";
    assert_eq!(reported(unit), vec![2, 3, 4, 5]);
}

#[test]
fn a_switch_that_covers_an_imported_type_is_not_reported() {
    let unit = "import { Color, Side, Shape, side } from './shared';\n\
                export function a(c: Color) { switch (c) { case Color.Red: return 1; case Color.Green: return 2; } }\n\
                export function b() { switch (side()) { case 'left': case 'right': return 1; } }\n\
                export function d(s: Shape) { switch (s.kind) { case 'circle': return 1; case 'square': return 2; } }\n\
                export function e(s: Side | null) { if (!s) return 0; switch (s) { case 'left': case 'right': return 1; } }\n";
    assert_eq!(reported(unit), Vec::<usize>::new());
}

#[test]
fn a_switch_on_an_open_type_is_reported() {
    let unit = "import { Box } from './shared';\n\
                export function a(x: string) { switch (x) { case 'a': return 1; } }\n\
                export function b(x: Box) { switch (x) { case null: return 1; } }\n\
                export function c(x: any) { switch (x) { case 1: return 1; } }\n\
                export function d(x: 'a' | number) { switch (x) { case 'a': return 1; } }\n";
    assert_eq!(reported(unit), vec![2, 3, 4, 5]);
}

#[test]
fn a_switch_on_a_type_the_resolver_does_not_know_is_not_reported() {
    let unit = "import { read, Kind } from 'missing';\n\
                export function a() { switch (read()) { case 'a': return 1; } }\n\
                export function b(k: Kind) { switch (k) { case 'a': return 1; } }\n\
                export function c<T extends string>(k: T) { switch (k) { case 'a': return 1; } }\n";
    assert_eq!(reported(unit), Vec::<usize>::new());
}

#[test]
fn a_value_that_earlier_statements_narrow_is_not_reported_for_what_they_rule_out() {
    let unit = "function isLeft(s: string): s is 'left' { return s === 'left'; }\n\
                export function a(s: 'left' | 'right') { if (isLeft(s)) return 0; switch (s) { case 'right': return 1; } }\n\
                export class V { state: 'on' | 'off' = 'on';\n\
                run() { if (this.state === 'off') return 0; switch (this.state) { case 'on': return 1; } } }\n";
    assert_eq!(reported(unit), Vec::<usize>::new());
}

const KINDS: &str = "function kind(v: unknown) { if (v === null) { return 'none'; } if (v === 1) { return 'one'; } return 'other'; }\n\
    const pick = (on: boolean) => on ? 'yes' : 'no';\n\
    declare const v: unknown; declare const on: boolean;\n";

#[test]
fn a_switch_over_every_literal_a_function_returns_is_not_reported() {
    let unit = format!(
        "{KINDS}switch (kind(v)) {{ case 'none': break; case 'one': break; case 'other': break; }}\n\
         switch (pick(on)) {{ case 'yes': break; case 'no': break; }}\n"
    );
    assert_eq!(reported(&unit), Vec::<usize>::new());
}

#[test]
fn a_switch_that_leaves_out_a_returned_literal_or_is_over_an_open_result_is_reported() {
    let unit = format!(
        "{KINDS}switch (kind(v)) {{ case 'none': break; case 'one': break; }}\n\
         switch (pick(on)) {{ case 'yes': break; }}\n\
         function one() {{ return 'a'; }} switch (one()) {{ case 'a': break; }}\n\
         function some(f: boolean) {{ if (f) {{ return 'a'; }} if (!f) {{ return 'b'; }} }} switch (some(on)) {{ case 'a': break; case 'b': break; }}\n\
         function mixed(f: boolean) {{ if (f) {{ return 'a'; }} return f as unknown as string; }} switch (mixed(on)) {{ case 'a': break; }}\n"
    );
    assert_eq!(reported(&unit), vec![4, 5, 6, 7, 8]);
}
