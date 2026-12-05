//! The scenarios of the Java `PythonWebFrameworkScenariosTest` the Rust port can run. The one that
//! needs the symbols view (`unused-method`) waits for it.

use super::common::{lines, repository};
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
