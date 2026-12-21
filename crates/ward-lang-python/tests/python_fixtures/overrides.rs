//! `arguments-differ` and `arguments-renamed` on overrides the committed fixtures do not reach.
use super::common::lines;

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

#[test]
fn a_renamed_parameter_of_a_special_method_is_not_reported_but_a_lost_one_is() {
    let renamed = |name: &str| lines("arguments-renamed", &child(&format!("def {name}(self, value):"), &format!("def {name}(self, item):")));
    let differs = |name: &str| lines("arguments-differ", &child(&format!("def {name}(self, value):"), &format!("def {name}(self):")));
    for name in ["__eq__", "__cmp__"] {
        assert!(renamed(name).is_empty(), "{name}");
        assert_eq!(differs(name), vec![7], "{name}");
    }
    assert_eq!(renamed("make"), vec![7]);
}
