//! The scenarios of the Java `PythonWebFrameworkScenariosTest`, and the whole-run symbols rules.

use super::common::{lines, repository, symbol_places};
use std::fs;

#[test]
fn a_flask_or_fastapi_corpus_is_pinned_and_reported() {
    let benchmark = repository().join("ward-cli/src/test/resources/benchmark");
    let report = fs::read_to_string(benchmark.join("flask-corpus-report.txt")).expect("report");
    assert!(report.contains("3.8.9"));
    assert!(report.contains("239fd7ccc433eac9787208225b449983aee2fd90922d7a8baa26579b739f72ba"));
    for name in ["flask-corpus-labels.txt", "flask-corpus-cost.txt"] {
        let file = fs::read_to_string(benchmark.join(name)).expect(name);
        assert!(!file.is_empty(), "{name} is committed");
    }
}

#[test]
fn a_test_method_named_by_the_framework() {
    let source = "import unittest\n\n\nclass CartTest(unittest.TestCase):\n    def setUp(self):\n        self.items = []\n\n    def test_empty(self):\n        self.assertEqual(self.items, [])\n";
    assert!(lines("naming", source).is_empty());
    assert_eq!(lines("naming", "def BadName():\n    pass\n"), vec![1]);
}

#[test]
fn methods_django_calls_by_name() {
    let source = "from django import forms\n\n\nclass SignupForm(forms.Form):\n    name = forms.CharField()\n\n    def clean_name(self):\n        return self.cleaned_data[\"name\"].strip()\n\n    def helper(self):\n        return 1\n";
    let found = symbol_places("unused-method", &[("app/sample.py", source)], &[]);
    assert_eq!(found, vec!["app/sample.py:10"]);
}

#[test]
fn a_template_word_counts_as_a_use() {
    let source = "class Project:\n    def get_n_down(self):\n        return 1\n";
    let sources = [("app/models.py", source)];
    assert_eq!(symbol_places("unused-method", &sources, &[]).len(), 1);
    let template = [("templates/p.html", "{{ project.get_n_down }}")];
    assert!(symbol_places("unused-method", &sources, &template).is_empty());
}

#[test]
fn an_import_under_type_checking_is_no_cycle() {
    let first = "import second\n\n\ndef run():\n    return second\n";
    let second = "from typing import TYPE_CHECKING\n\nif TYPE_CHECKING:\n    import first\n";
    let sources = [("first.py", first), ("second.py", second)];
    assert!(symbol_places("cyclic-import", &sources, &[]).is_empty());
    let ring = [("first.py", first), ("second.py", "import first\n")];
    assert_eq!(symbol_places("cyclic-import", &ring, &[]), vec!["first.py:1"]);
}
