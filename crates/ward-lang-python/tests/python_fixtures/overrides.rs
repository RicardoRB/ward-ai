//! `arguments-differ` and `arguments-renamed` on overrides the committed fixtures do not reach.
use super::common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_python::application::checks::python_providers;

/// The lines `ward:python/<rule>` reports on `source`.
fn lines(rule: &str, source: &str) -> Vec<usize> {
    let registry = CheckRegistry::new(python_providers()).expect("registry");
    let (runner, frontends) = engine(registry);
    let units = [SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit")];
    let chosen: Vec<_> = rules()
        .into_iter()
        .filter(|candidate| candidate.id() == format!("ward:python/{rule}"))
        .collect();
    assert_eq!(chosen.len(), 1, "one rule named {rule}");
    let result = runner.run(&units, &frontends, &chosen);
    assert!(result.execution_errors().is_empty());
    result
        .findings()
        .iter()
        .filter_map(|finding| finding.line())
        .collect()
}

fn child(base: &str, child: &str) -> String {
    format!(
        "class Base:\n    {base}\n        pass\n\n\nclass Child(Base):\n    {child}\n        pass\n"
    )
}

#[test]
fn a_changed_positional_count_differs_but_an_optional_extra_or_variadic_does_not() {
    let differs = |base: &str, over: &str| lines("arguments-differ", &child(base, over));
    assert_eq!(differs("def f(self, a):", "def f(self):"), vec![7]);
    assert_eq!(differs("def f(self, a):", "def f(self, a, b):"), vec![7]);
    assert!(differs("def f(self, a):", "def f(self, a, b=1):").is_empty());
    assert!(differs("def f(self, a):", "def f(self, *args):").is_empty());
    assert!(differs("def f(self, a):", "def f(self, a, **kwargs):").is_empty());
    assert!(differs("def f(self, a):", "def f(self, a):").is_empty());
}

#[test]
fn keyword_only_parameters_and_variadics_are_compared() {
    let differs = |base: &str, over: &str| lines("arguments-differ", &child(base, over));
    assert_eq!(differs("def f(self, *, k):", "def f(self):"), vec![7]);
    assert_eq!(differs("def f(self, *args):", "def f(self):"), vec![7]);
    assert_eq!(differs("def f(self, **kw):", "def f(self):"), vec![7]);
    assert!(differs("def f(self, *, k):", "def f(self, *, k):").is_empty());
}

#[test]
fn constructors_and_name_mangled_methods_are_left_alone() {
    let differs = |base: &str, over: &str| lines("arguments-differ", &child(base, over));
    assert!(differs("def __init__(self, a):", "def __init__(self):").is_empty());
    assert!(differs("def __f(self, a):", "def __f(self):").is_empty());
    // Only a name with two or more leading underscores is private.
    assert_eq!(differs("def _f(self, a):", "def _f(self):"), vec![7]);
}

#[test]
fn a_renamed_parameter_is_reported_but_an_ignored_name_is_not() {
    let renamed = |base: &str, over: &str| lines("arguments-renamed", &child(base, over));
    assert_eq!(renamed("def f(self, a):", "def f(self, b):"), vec![7]);
    assert!(renamed("def f(self, a):", "def f(self, a):").is_empty());
    assert!(renamed("def f(self, a):", "def f(self, _):").is_empty());
    assert!(renamed("def f(self, a):", "def f(self, _unused):").is_empty());
    assert!(renamed("def f(self, a):", "def f(self, dummy):").is_empty());
}

#[test]
fn an_override_through_an_intermediate_class_and_a_class_of_another_module_is_compared() {
    let source = "class A:\n    def f(self, a):\n        pass\n\n\nclass B(A):\n    pass\n\n\nclass C(B):\n    def f(self):\n        pass\n";
    assert_eq!(lines("arguments-differ", source), vec![11]);
    let outside = "from other import A\n\n\nclass C(A):\n    def f(self):\n        pass\n";
    assert!(lines("arguments-differ", outside).is_empty());
}
