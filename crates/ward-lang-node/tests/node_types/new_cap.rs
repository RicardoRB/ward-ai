//! The new-cap check over the native facts of a project of two files, where the type facts decide
//! what a name that another module of the project gave stands for.

use super::scenarios::{UNIT, project};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_engine::domain::check::{RuleCheck, ScopeView, UnitViews, visits};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::symbols::new_cap::NewCapCheck;
use ward_lang_node::domain::scopes::NodeScopes;

/// The lines of the findings on `app`, with the native facts of a project that also has
/// `src/helpers.ts`.
fn reported_lines(app: &str, helpers: &str) -> Vec<usize> {
    let project = project(app).file("src/helpers.ts", helpers);
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, app).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(none));
    let views = UnitViews { scopes: Some(ScopeView::new(analysis.analyze(&unit, &tree), analysis)), ..UnitViews::default() };
    let check = NewCapCheck("m".to_owned());
    let need = check.needs();
    let spans: Vec<_> = visits(&tree, &|kind| need.node_kinds.contains(kind)).iter().map(|visit| visit.node.span).collect();
    let facts = project.facts().facts_of(&unit, &spans, &need.facts);
    let found = check.matches_typed_viewed(&tree, &unit, &facts, &views);
    found.iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

#[test]
fn a_plain_function_of_the_project_that_is_named_like_a_constructor_is_reported() {
    let app = "import { OK } from './helpers';\nconst ok = OK(1);\n";
    let helpers = "export function OK(value: number): { value: number } { return { value }; }\n";
    assert_eq!(reported_lines(app, helpers), vec![2]);
}

#[test]
fn a_function_of_the_project_that_takes_children_is_a_component() {
    let app = "import { Fragment } from './helpers';\nconst all = Fragment({ children: [] });\n";
    let declared = "export function Fragment({ children }: { children?: Node[] }): Node[] { return children ?? []; }\n";
    assert_eq!(reported_lines(app, declared), Vec::<usize>::new());
    let arrow = "export const Fragment = ({ children }: { children?: Node[] }) => children ?? [];\n";
    assert_eq!(reported_lines(app, arrow), Vec::<usize>::new());
}

#[test]
fn a_function_of_the_project_that_returns_an_element_is_a_component() {
    let app = "import { Badge } from './helpers';\nconst badge = Badge();\n";
    let helpers = "export function Badge(): JSX.Element { return null as any; }\n";
    assert_eq!(reported_lines(app, helpers), Vec::<usize>::new());
}

#[test]
fn a_function_of_the_project_whose_return_type_nothing_says_is_not_reported() {
    let app = "import { Header, Build } from './helpers';\nconst a = Header();\nconst b = Build(1);\n";
    let helpers = "export function Header() { return null; }\nexport const Build = (value: number) => ({ value });\n";
    assert_eq!(reported_lines(app, helpers), Vec::<usize>::new());
}

#[test]
fn an_arrow_or_function_constant_of_the_project_with_a_written_return_type_is_reported() {
    let app = "import { OK } from './helpers';\nconst ok = OK(value);\n";
    let result = "export type OK<T> = { status: \"valid\"; value: T };\n";
    let constants = [
        "export const OK = <T>(value: T): OK<T> => ({ status: \"valid\", value });\n",
        "export const OK = <T>(value: T): OK<T> => { return { status: \"valid\", value }; };\n",
        "export const OK = function <T>(value: T): OK<T> { return { status: \"valid\", value }; };\n",
        "export const OK = (value: number): OK<number> => ({ status: \"valid\", value });\n",
    ];
    for constant in constants {
        assert_eq!(reported_lines(app, &format!("{result}{constant}")), vec![2], "{constant}");
    }
}

#[test]
fn a_function_of_the_project_that_gives_an_element_or_says_no_result_is_not_reported() {
    let app = "import { Badge } from './helpers';\nconst badge = Badge();\n";
    let constants = [
        "export const Badge = (): JSX.Element => null as any;\n",
        "export const Badge = (): React.ReactNode | null => null;\n",
        "export const Badge: FC = () => null;\n",
        "export const Badge = () => ({ label: 'new' });\n",
        "export const Badge = function () { return 1; };\n",
        "export let Badge = (): string => '';\n",
        "export const Badge = (): any => null;\n",
        "export function Badge(): unknown { return null; }\n",
    ];
    for constant in constants {
        assert_eq!(reported_lines(app, constant), Vec::<usize>::new(), "{constant}");
    }
}

#[test]
fn a_function_of_the_project_that_returns_a_jsx_node_is_a_component() {
    let app = "import { Fragment } from './helpers';\nconst all = Fragment({ items: [] });\n";
    let helpers = "export class JSXNode { tag = String(); }\nexport function Fragment(props: Record<string, unknown>): JSXNode { return props as any; }\n";
    assert_eq!(reported_lines(app, helpers), Vec::<usize>::new());
    let other = helpers.replace("JSXNode", "Result");
    assert_eq!(reported_lines(app, &other), vec![2]);
}

const DECORATORS: &str = "type Guarded<K> = MethodDecorator & ClassDecorator & { key: K };\n\
    export declare function Guard(...guards: unknown[]): MethodDecorator & ClassDecorator;\n\
    export declare const Meta: <K>(key: K) => Guarded<K>;\n\
    export declare function Raw(): (target: Function) => void;\n\
    export declare function Member(): (target: object, key: string | symbol) => void;\n\
    export declare function Make(value: number): (entry: object) => boolean;\n";

#[test]
fn a_call_that_gives_a_decorator_is_a_decorator_factory_without_an_at() {
    let app = "import { Guard, Meta, Raw, Member } from './helpers';\n\
               export const a = () => Guard(1);\nexport const b = () => Meta('k');\nRaw();\nMember();\n";
    assert_eq!(reported_lines(app, DECORATORS), Vec::<usize>::new());
    let local = "import { Meta } from './helpers';\nconst Wrapped = () => Meta('k');\nWrapped();\n";
    assert_eq!(reported_lines(local, DECORATORS), Vec::<usize>::new());
}

#[test]
fn a_function_that_gives_another_function_is_no_decorator_factory() {
    let app = "import { Make } from './helpers';\nconst made = Make(1);\n";
    assert_eq!(reported_lines(app, DECORATORS), vec![2]);
}
