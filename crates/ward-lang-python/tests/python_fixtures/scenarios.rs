//! The scenarios of the Java `PythonWebFrameworkScenariosTest`, and the whole-run symbols rules.

use super::common::{lines, messages, project_lines, repository, symbol_certainties, symbol_places};
use std::fs;

#[test]
fn a_flask_or_fastapi_corpus_is_pinned_and_reported() {
    let benchmark = repository().join("testdata/benchmark");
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
    assert_eq!(
        symbol_places("cyclic-import", &ring, &[]),
        vec!["first.py:1"]
    );
}

#[test]
fn an_import_in_a_function_body_breaks_a_cycle() {
    let first = "import second\n\n\ndef run():\n    return second\n";
    let deferred = "def later():\n    import first\n    return first\n";
    let from_import = "def later():\n    from first import run\n    return run\n";
    for second in [deferred, from_import] {
        let sources = [("first.py", first), ("second.py", second)];
        assert!(symbol_places("cyclic-import", &sources, &[]).is_empty(), "{second}");
    }
    let class_body = "class Late:\n    import first\n";
    let ring = [("first.py", first), ("second.py", class_body)];
    assert_eq!(symbol_places("cyclic-import", &ring, &[]), vec!["first.py:1"]);
    let top_level = "import first\n\n\ndef later():\n    import first\n";
    let both = [("first.py", first), ("second.py", top_level)];
    assert_eq!(symbol_places("cyclic-import", &both, &[]), vec!["first.py:1"]);
}

const CHECKS: &str = "from urllib.parse import urljoin, urlparse\nfrom flask import request\n\n\ndef _same_host(target):\n    ref = urlparse(request.host_url)\n    test = urlparse(urljoin(request.host_url, target))\n    return ref.netloc == test.netloc\n\n\ndef is_safe_url(target):\n    if not target:\n        return False\n    return _same_host(target)\n";

#[test]
fn a_validator_of_another_file_proves_the_redirect() {
    let user = "from flask import redirect, request\nfrom pkg import checks\n\n\ndef go():\n    if checks.is_safe_url(request.args.get(\"next\")):\n        return redirect(request.args.get(\"next\"))\n    return None\n\n\ndef bad():\n    return redirect(request.args.get(\"next\"))\n";
    let sources = [
        ("pkg/__init__.py", ""),
        ("pkg/checks.py", CHECKS),
        ("pkg/views.py", user),
    ];
    assert_eq!(
        project_lines("untrusted-redirect", &sources),
        vec!["pkg/views.py:12"]
    );
}

#[test]
fn a_later_handler_of_a_base_class_declared_in_another_file_hides_the_finding() {
    let errors = "class Base(Exception):\n    pass\n\n\nclass Sub(Base):\n    pass\n";
    let caught = "from errors import Base, Sub\n\n\ndef run():\n    try:\n        go()\n    except Sub:\n        raise\n    except Base:\n        log()\n";
    let wrong_way = "from errors import Base, Sub\n\n\ndef run():\n    try:\n        go()\n    except Base:\n        raise\n    except Sub:\n        log()\n";
    let first = [("errors.py", errors), ("caught.py", caught)];
    assert!(project_lines("try-except-raise", &first).is_empty());
    let second = [("errors.py", errors), ("wrong.py", wrong_way)];
    assert_eq!(project_lines("try-except-raise", &second), vec!["wrong.py:7"]);
}

#[test]
fn an_attribute_stored_on_a_foreign_object_is_reported_only_when_the_project_owns_it() {
    use ward_analysis_api::domain::ir::Certainty;
    let own = "class Box:\n    def __init__(self):\n        self.size = 1\n";
    let foreign = "def open_store(g, sqlite3):\n    g.db = sqlite3.connect(\"x\")\n    g.db.row_factory = sqlite3.Row\n    return g.db\n";
    let annotated = "from own import Box\n\n\ndef mark(box: Box):\n    box.label = 1\n";
    assert_eq!(
        symbol_certainties("unused-attribute", &[("own.py", own)], &[]),
        vec![("own.py:3".to_owned(), Certainty::High)]
    );
    assert!(symbol_certainties("unused-attribute", &[("store.py", foreign)], &[]).is_empty());
    assert_eq!(
        symbol_certainties("unused-attribute", &[("own.py", own), ("mark.py", annotated)], &[]),
        vec![("mark.py:5".to_owned(), Certainty::High), ("own.py:3".to_owned(), Certainty::High)]
    );
}

#[test]
fn the_folder_a_project_was_scanned_in_is_no_first_party_module() {
    let sources = [
        ("flask/src/flask/__init__.py", ""),
        ("flask/examples/demo/views.py", "from flask import g\nfrom werkzeug import utils\n"),
        ("flask/examples/demo/widgets/__init__.py", ""),
        ("flask/examples/demo/tests/test_views.py", "import pytest\nfrom flask import g\n\nfrom widgets import show\n"),
        ("flask/tests/__init__.py", ""),
        ("flask/tests/helpers.py", ""),
        ("flask/examples/celery/make_celery.py", ""),
        ("flask/examples/celery/src/task_app/views.py", "from celery import Task\nfrom flask import g\n"),
        ("flask/tests/test_ok.py", "import pytest\nimport flask\nfrom tests.helpers import build\n"),
        ("flask/tests/test_late.py", "from tests.helpers import build\nimport pytest\n"),
    ];
    assert_eq!(project_lines("wrong-import-order", &sources), vec!["flask/tests/test_late.py:2"]);
}

#[test]
fn a_definition_in_a_tests_folder_is_reported_with_low_certainty() {
    let sources = [
        ("app/tests/support/factory.py", "def create():\n    return 1\n"),
        ("app/tools/plain.py", "def create_plain():\n    return 1\n"),
    ];
    let low = ward_analysis_api::domain::ir::Certainty::Low;
    let high = ward_analysis_api::domain::ir::Certainty::High;
    assert_eq!(
        symbol_certainties("unused-function", &sources, &[]),
        vec![("app/tests/support/factory.py:1".to_owned(), low), ("app/tools/plain.py:1".to_owned(), high)]
    );
}

#[test]
fn a_typing_only_import_is_first_party_when_the_project_offers_the_module() {
    let sources = [
        ("app/__init__.py", ""),
        ("app/models.py", "class User: ...\n"),
        ("app/views.py", "from __future__ import annotations\n\nimport requests\nfrom app.models import User\n\n\ndef show(user: User, session: requests.Session) -> None:\n    return None\n"),
    ];
    assert_eq!(project_lines("typing-only-first-party-import", &sources), vec!["app/views.py:4"]);
    assert_eq!(project_lines("typing-only-third-party-import", &sources), vec!["app/views.py:3"]);
}

#[test]
fn a_file_of_a_library_that_reads_annotations_while_running_is_left_alone() {
    let sources = [
        ("app/models.py", "class User: ...\n"),
        ("app/schema.py", "from __future__ import annotations\n\nimport requests\nfrom pydantic import BaseModel\n\n\nclass Reply(BaseModel):\n    session: requests.Session\n"),
        ("app/plain.py", "import requests\n\n\ndef show(session: requests.Session) -> None:\n    return None\n"),
    ];
    assert_eq!(project_lines("typing-only-third-party-import", &sources), Vec::<String>::new());
}

#[test]
fn a_test_case_class_is_not_unused_even_when_its_base_is_declared_in_another_file() {
    let sources = [
        ("tests/base.py", "import unittest\n\n\nclass BaseTests(unittest.TestCase):\n    pass\n"),
        ("tests/cases.py", "from tests.base import BaseTests\n\n\nclass ParserTests(BaseTests):\n    pass\n\n\nclass Helper:\n    pass\n"),
    ];
    assert_eq!(
        symbol_certainties("unused-class", &sources, &[])
            .into_iter()
            .map(|(line, _)| line)
            .collect::<Vec<_>>(),
        vec!["tests/cases.py:8".to_owned()]
    );
}

#[test]
fn an_attribute_of_an_object_from_a_module_of_the_project_is_still_reported() {
    use ward_analysis_api::domain::ir::Certainty;
    let sources = [
        ("app/__init__.py", "class Settings:\n    pass\n\n\nsettings = Settings()\n"),
        ("app/boot.py", "from app import settings\nfrom flask import Flask\n\nsettings.debug_mode = True\napplication = Flask(__name__)\napplication.url_map = None\n"),
    ];
    assert_eq!(
        symbol_certainties("unused-attribute", &sources, &[]),
        vec![("app/boot.py:4".to_owned(), Certainty::High)]
    );
}

fn asserts(count: usize) -> String {
    let mut source = String::from("def check():\n");
    for index in 0..count {
        source.push_str(&format!("    assert {index} == {index}\n"));
    }
    source
}

fn fastest(source: &str, rounds: usize) -> std::time::Duration {
    (0..rounds)
        .map(|_| {
            let start = std::time::Instant::now();
            assert!(!lines("assert", source).is_empty());
            start.elapsed()
        })
        .min()
        .expect("one round")
}

/// A file with thousands of `assert` statements took 30 s (#1325): the rule's `not-root-shape`
/// scanned the whole tree again for each statement. Four times the statements must cost about four
/// times as much (a quadratic rule costs sixteen times), with room for a noisy machine.
#[test]
fn the_assert_rule_takes_time_in_proportion_to_the_statements() {
    let (small, large) = (asserts(1_000), asserts(4_000));
    assert_eq!(lines("assert", &large).len(), 4_000);
    let (short, long) = (fastest(&small, 3), fastest(&large, 3));
    assert!(long < short * 10, "1000 asserts took {short:?} and 4000 took {long:?}");
}

const NEVER_USER: &str = "def pick(kind):\n    if kind == \"a\":\n        value = 1\n    elif kind == \"b\":\n        value = 2\n    else:\n        CALL\n    return value\n";
const NEVER_HOME: &str = "from typing import NoReturn\n\n\ndef fail(msg) -> NoReturn:\n    raise SystemExit(msg)\n";
const PLAIN_HOME: &str = "def fail(msg):\n    raise SystemExit(msg)\n";

fn never_case(imports: &str, call: &str, files: &[(&str, &str)]) -> Vec<String> {
    let user = format!("{imports}\n\n{}", NEVER_USER.replace("CALL", call));
    let mut sources = files.to_vec();
    sources.push(("app.py", &user));
    project_lines("possibly-used-before-assignment", &sources)
}

#[test]
fn a_no_return_function_of_another_file_ends_the_branch() {
    let home = [("util.py", NEVER_HOME)];
    assert!(never_case("from util import fail", "fail(\"bad\")", &home).is_empty());
    assert!(never_case("import util", "util.fail(\"bad\")", &home).is_empty());
    assert!(never_case("from util import fail as die", "die(\"bad\")", &home).is_empty());
    let nested = [("pkg/__init__.py", ""), ("pkg/util.py", NEVER_HOME)];
    assert!(never_case("from pkg.util import fail as die", "die(\"bad\")", &nested).is_empty());
    assert!(never_case("import pkg.util", "pkg.util.fail(\"bad\")", &nested).is_empty());
}

#[test]
fn a_no_return_function_re_exported_by_a_package_ends_the_branch() {
    let files = [
        ("pkg/__init__.py", "from .util import fail\n"),
        ("pkg/util.py", NEVER_HOME),
    ];
    assert!(never_case("from pkg import fail", "fail(\"bad\")", &files).is_empty());
}

#[test]
fn a_function_of_another_file_that_may_return_keeps_the_finding() {
    let plain = [("util.py", PLAIN_HOME)];
    assert_eq!(
        never_case("from util import fail", "fail(\"bad\")", &plain),
        vec!["app.py:10"]
    );
    let other = [("util.py", NEVER_HOME), ("other.py", PLAIN_HOME)];
    assert_eq!(
        never_case("from other import fail", "fail(\"bad\")", &other),
        vec!["app.py:10"]
    );
    let missing = [("util.py", NEVER_HOME)];
    assert_eq!(
        never_case("from elsewhere import fail", "fail(\"bad\")", &missing),
        vec!["app.py:10"]
    );
}

#[test]
fn a_no_return_name_from_the_typing_extensions_module_counts() {
    let home = [(
        "util.py",
        "import typing_extensions as te\n\n\ndef fail(msg) -> te.Never:\n    raise SystemExit(msg)\n",
    )];
    assert!(never_case("from util import fail", "fail(\"bad\")", &home).is_empty());
}

const MODEL_BASE: &str = "from pydantic import BaseModel\n\n\nclass AppModel(BaseModel):\n    pass\n";

#[test]
fn a_model_base_class_of_another_file_copies_the_defaults_of_its_subclasses() {
    let absolute = "from pkg.base import AppModel\n\n\nclass Settings(AppModel):\n    tags: list[str] = []\n";
    let relative = "from .base import AppModel\n\n\nclass Options(AppModel):\n    names = {}\n";
    let sources = [
        ("pkg/__init__.py", ""),
        ("pkg/base.py", MODEL_BASE),
        ("pkg/settings.py", absolute),
        ("pkg/options.py", relative),
    ];
    assert!(project_lines("mutable-class-default", &sources).is_empty());
}

#[test]
fn a_plain_base_class_of_another_file_leaves_the_defaults_reported() {
    let plain = "class Plain:\n    pass\n";
    let holder = "from pkg.plain import Plain\n\n\nclass Holder(Plain):\n    tags = []\n";
    let sources = [("pkg/__init__.py", ""), ("pkg/plain.py", plain), ("pkg/holder.py", holder)];
    assert_eq!(project_lines("mutable-class-default", &sources), vec!["pkg/holder.py:5"]);
}

#[test]
fn a_model_base_class_below_a_source_folder_is_found_by_its_imported_name() {
    let derived = "from pkg.base import AppModel\n\n\nclass Settings(AppModel):\n    tags: list[str] = []\n";
    let sources = [("src/pkg/base.py", MODEL_BASE), ("src/pkg/settings.py", derived)];
    assert!(project_lines("mutable-class-default", &sources).is_empty());
}

#[test]
fn the_extraneous_exception_message_names_the_exception() {
    let source = "def a(x):\n    \"\"\"Check.\n\n    Raises:\n        ValueError: when bad.\n        KeyError: when absent.\n\n    \"\"\"\n    raise ValueError(x)\n";
    let found = messages("docstring-extraneous-exception", source);
    assert_eq!(found, vec!["the Raises section documents KeyError, which the function does not raise"]);
}

#[test]
fn the_two_method_count_rules_say_what_each_counts() {
    let methods: String = (0..21).map(|n| format!("    def m{n}(self):\n        return {n}\n")).collect();
    let source = format!("class Many:\n{methods}    def _hidden(self):\n        return 0\n");
    assert_eq!(
        messages("too-many-public-methods", &source),
        vec!["class has 21 public method names (names that do not start with an underscore, a property counted once); the limit is 20"]
    );
    assert!(messages("method-count", &source).is_empty());
}

#[test]
fn the_messages_name_the_wanted_first_argument_and_the_repeated_import() {
    let declared = "from sqlalchemy.orm import declared_attr\n\n\nclass A:\n    @declared_attr\n    def owner(self):\n        return 1\n\n    def size(x):\n        return x\n";
    assert_eq!(
        messages("invalid-first-argument-name-for-method", declared),
        vec!["method should have \"cls\" as its first argument", "method should have \"self\" as its first argument"]
    );
    let repeated = "from os import sep\nfrom os import sep\n\nprint(sep)\n";
    assert_eq!(
        messages("reimported", repeated),
        vec!["'from os import sep' repeats an earlier import of the same module; remove the duplicate"]
    );
}
