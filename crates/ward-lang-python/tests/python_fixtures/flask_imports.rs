//! `flask-insecure-config` and `server-side-request-forgery` read which libraries a file imports.
use super::common::lines;

fn flask_setting(head: &str) -> Vec<usize> {
    lines("flask-insecure-config", &format!("{head}app.secret_key = \"placeholder\"\n"))
}

#[test]
fn a_file_that_imports_flask_in_any_form_is_checked() {
    for head in ["import flask\n", "from flask import Flask\n", "import os, flask\n", "import flask.json\n", "from flask.json import dumps\n"] {
        assert_eq!(flask_setting(head), vec![2], "{head}");
    }
}

#[test]
fn a_file_that_only_names_flask_is_not_checked() {
    for head in ["import os\n", "from json import flask\n", "import pkg.flask\n", "from . import flask\n", "from .flask import dumps\n"] {
        assert!(flask_setting(head).is_empty(), "{head}");
    }
}

const FORWARD: &str = "import httpx\nimport requests\n\n\ndef forward(request):\n    return requests.get(request.headers[\"x-url\"])\n\n\n";

#[test]
fn a_function_only_mentioned_elsewhere_is_not_an_event_hook() {
    let mentioned = format!("{FORWARD}register(forward)\n");
    assert_eq!(lines("server-side-request-forgery", &mentioned), vec![6]);
    let hooked = format!("{FORWARD}client = httpx.Client(event_hooks={{\"request\": [forward]}})\n");
    assert!(lines("server-side-request-forgery", &hooked).is_empty());
}

#[test]
fn a_parameter_annotated_with_a_class_of_another_library_is_not_flask() {
    let head = "from flask import Flask\nfrom sqlalchemy import Engine\n\n\n";
    let setting = "    app.secret_key = \"placeholder\"\n";
    let other = format!("{head}def configure(app: Engine):\n{setting}");
    assert!(lines("flask-insecure-config", &other).is_empty());
    let own = format!("{head}def configure(app: Flask):\n{setting}");
    assert_eq!(lines("flask-insecure-config", &own), vec![6]);
}
