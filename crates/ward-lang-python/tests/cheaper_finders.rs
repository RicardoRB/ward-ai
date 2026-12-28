//! The findings near the conditions that the finders read in a cheaper order.

use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_engine::domain::check::{ScopeView, text};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::checks::helpers::{module_definitions, spells};
use ward_lang_python::domain::checks::{
    CallSpec, Hit, ambiguous_character_in_string, call_to, indented_form_feed, loop_variable,
    multi_line_implicit_string_concatenation, redefinitions,
};
use ward_lang_python::domain::flow::import_aliases;
use ward_lang_python::domain::places::Steps;
use ward_lang_python::domain::scopes::PythonScopes;

fn parsed(source: &str) -> (SourceUnit, SyntaxNode) {
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit");
    let tree = PythonFrontend.parse(&unit).tree;
    (unit, tree)
}

fn lines(hits: &[Hit]) -> Vec<usize> {
    hits.iter().map(|hit| hit.span.start_line()).collect()
}

fn redefined(source: &str) -> Vec<usize> {
    let (unit, tree) = parsed(source);
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    let analysis = Arc::new(PythonScopes::new(none));
    let view = ScopeView::new(analysis.analyze(&unit, &tree), analysis);
    lines(&redefinitions(&tree, &view, &Steps::default()))
}

#[test]
fn a_redefinition_replaces_the_last_definition_of_its_name() {
    let plain = "def f():\n    pass\ndef g():\n    pass\ndef f():\n    pass\ndef f():\n    pass\n";
    assert_eq!(redefined(plain), [5, 7]);
    let used_between = "def f():\n    pass\nf()\ndef f():\n    pass\n";
    assert!(redefined(used_between).is_empty());
    // only the definition just before counts, though an earlier one was used
    let used_first = "def f():\n    pass\nf()\ndef f():\n    pass\ndef f():\n    pass\n";
    assert_eq!(redefined(used_first), [6]);
}

#[test]
fn a_decorated_function_is_not_replaced() {
    let overload = "@overload\ndef f(a: int):\n    pass\n@typing.overload\ndef f(a: str):\n    pass\ndef f(a):\n    pass\n";
    assert!(redefined(overload).is_empty());
    let method = "class C:\n    @bindings.add('x')\n    def _(e):\n        pass\n    @register\n    def f(self):\n        pass\n    def f(self):\n        pass\n";
    assert!(redefined(method).is_empty());
    let later = "def f():\n    pass\n@register\ndef f():\n    pass\ndef f():\n    pass\n";
    assert_eq!(redefined(later), [4]);
}

#[test]
fn a_definition_repeated_at_module_level_is_not_one() {
    let source = "def a():\n    def nested():\n        pass\ndef b():\n    pass\nclass b:\n    pass\nif x:\n    def c():\n        pass\n@d\ndef e():\n    pass\nclass F:\n    def g(self):\n        pass\n";
    let (_, tree) = parsed(source);
    let mut names: Vec<String> = module_definitions(&tree).into_keys().collect();
    names.sort();
    assert_eq!(names, ["F", "a"]);
}

#[test]
fn an_import_is_read_wherever_a_statement_can_stand() {
    let source = "def f():\n    import a.b as c\nif x:\n    from d import e\nelif y:\n    from d import f as g\ntry:\n    import h\nexcept ImportError:\n    import i as h2\nclass C:\n    with x:\n        import j\nfor y in z: import k\nmatch v:\n    case 1:\n        import m\n@n\nasync def o():\n    while p:\n        import q\n";
    let (_, tree) = parsed(source);
    let mut names: Vec<String> = import_aliases(&tree, None).into_keys().collect();
    names.sort();
    assert_eq!(names, ["c", "e", "g", "h", "h2", "j", "k", "m", "q"]);
}

fn calls(spec: CallSpec, source: &str) -> Vec<usize> {
    let (unit, tree) = parsed(source);
    lines(&call_to(spec)(&tree, &unit))
}

fn spec(callee: &str) -> CallSpec {
    CallSpec { callees: BTreeSet::from([callee.to_owned()]), ..CallSpec::default() }
}

#[test]
fn a_call_is_resolved_by_the_path_at_its_start() {
    let source = "import os as o\nasync def f():\n    await o.system('x')\n    o.system\n    o.system.real('x')\n    o[0].system('x')\n    o.system('x').wait()\n    g(o.system)\n    await o.system\n";
    assert_eq!(calls(spec("os.system"), source), [3, 7]);
    let statement = CallSpec { as_statement: true, ..spec("os.system") };
    assert_eq!(calls(statement, source), [7]);
}

#[test]
fn a_builtin_name_bound_by_a_function_around_the_call_is_not_one() {
    let source = "def f(open):\n    open('a')\ndef g():\n    open = h\n    def i():\n        open('b')\ndef j():\n    open('c')\nopen('d')\n";
    assert_eq!(calls(spec("open"), source), [8, 9]);
}

fn unused_targets(source: &str) -> Vec<usize> {
    let (unit, tree) = parsed(source);
    lines(&loop_variable("unused").expect("known")(&tree, &unit))
}

#[test]
fn an_f_string_reads_a_loop_target_as_a_word_of_its_own() {
    for used in ["f'{i}'", "F'a {x + i}'", "rf'{i:>3}'", "f'ii {i}'"] {
        assert!(unused_targets(&format!("for i in x:\n    p({used})\n")).is_empty(), "{used}");
    }
    for unused in ["'{i}'", "f'{a.i}'", "f'{ii}'", "f'{i_}'", "f'{_i}'", "f'i'", "b'{i}'"] {
        assert_eq!(unused_targets(&format!("for i in x:\n    p({unused})\n")), [1], "{unused}");
    }
}

#[test]
fn a_form_feed_in_a_string_or_at_the_start_of_a_line_is_not_reported() {
    let (unit, tree) = parsed("é = 1\n\u{c}x = '''\n  \u{c}'''\nif x:\n    y = 1\n  \u{c}\n");
    assert_eq!(lines(&indented_form_feed(&tree, &unit)), [6]);
}

#[test]
fn hits_after_other_letters_than_ascii_ones_stand_on_their_characters() {
    let (unit, tree) = parsed("é = '𝔘é'\r\nx = \"é\" \\\r\n    \"b\"\r\ny = 'é v\u{430}r'\r\n");
    let joined = multi_line_implicit_string_concatenation(&tree, &unit);
    assert_eq!(joined.iter().map(|hit| (hit.span.start_line(), hit.span.start_column(), hit.span.end_line(), hit.span.end_column())).collect::<Vec<_>>(), [(2, 5, 3, 7)]);
    let ambiguous = ambiguous_character_in_string(&tree, &unit);
    assert_eq!(ambiguous.iter().map(|hit| (hit.span.start_line(), hit.span.start_column())).collect::<Vec<_>>(), [(4, 9)]);
}

#[test]
fn a_node_spells_a_word_when_its_text_is_the_word() {
    let (_, tree) = parsed("for i in x:\n    a.b(key=value)\n    s = f'{i}' + 'in'\nclass C(D):\n    pass\n");
    let mut pending = vec![&tree];
    let mut spelled = 0;
    while let Some(node) = pending.pop() {
        for word in ["", "in", ".", "(", "a.b", "(key=value)", "a.b(key=value", "key=value", "i", "class", "classC"] {
            assert_eq!(spells(node, word), text(node) == word, "{} {word:?}", node.kind);
            spelled += usize::from(spells(node, word));
        }
        pending.extend(&node.children);
    }
    assert!(spelled > 10, "{spelled}");
}
