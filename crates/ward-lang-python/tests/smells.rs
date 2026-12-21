#![forbid(unsafe_code)]

use ward_lang_python::domain::checks::{Find, Hit, empty_else_block, empty_if_block, swallowed_exception};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;

fn run(find: Find, source: &str) -> Vec<Hit> {
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit");
    let tree = PythonFrontend.parse(&unit).tree;
    find(&tree, &unit)
}

fn values(source: &str) -> Vec<String> {
    run(swallowed_exception, source).into_iter().map(|hit| hit.value).collect()
}

#[test]
fn a_handler_says_how_it_leaves() {
    let source = "for x in y:\n    try:\n        f()\n    except Exception:\n        continue\n    except BaseException:\n        break\n    except:\n        return 1\n";
    assert_eq!(values(source), ["continues", "breaks", "returns"]);
}

#[test]
fn only_broad_catches_are_reported_and_named_types_are_not() {
    assert_eq!(values("try:\n    f()\nexcept:\n    return 1\n").len(), 1);
    assert_eq!(values("try:\n    f()\nexcept (KeyError, builtins.Exception):\n    return 1\n").len(), 1);
    assert!(values("try:\n    f()\nexcept errors():\n    return 1\n").is_empty());
    assert!(values("try:\n    f()\nexcept (KeyError, OSError):\n    return 1\n").is_empty());
    assert!(values("try:\n    f()\nexcept User.DoesNotExist:\n    return None\n").is_empty());
}

#[test]
fn the_bound_name_read_in_the_value_or_an_f_string_is_not_swallowed() {
    assert!(values("try:\n    f()\nexcept Exception as e:\n    return g(e)\n").is_empty());
    assert!(values("try:\n    f()\nexcept Exception as e:\n    return f\"{e}\"\n").is_empty());
    assert_eq!(values("try:\n    f()\nexcept Exception as e:\n    return \"e\"\n").len(), 1);
}

#[test]
fn a_handler_with_two_statements_is_not_this_rule() {
    assert!(values("try:\n    f()\nexcept Exception:\n    x = 1\n    return x\n").is_empty());
}

#[test]
fn an_empty_branch_is_found_by_its_keyword() {
    let hits = run(empty_if_block, "if a:\n    pass\nelif b:\n    ...\nelse:\n    f()\n");
    let lines: Vec<usize> = hits.iter().map(|hit| hit.span.start_line()).collect();
    assert_eq!(lines, [1, 3]);
    assert!(run(empty_if_block, "if TYPE_CHECKING:\n    pass\n").is_empty());
    assert!(run(empty_if_block, "if typing.TYPE_CHECKING:\n    pass\n").is_empty());
    assert_eq!(run(empty_if_block, "if x.TYPE_CHECKING:\n    pass\n").len(), 1);
}

#[test]
fn an_empty_else_is_found_after_if_for_while_and_try() {
    let source = "if a:\n    f()\nelse:\n    pass\nfor i in j:\n    f()\nelse:\n    ...\nwhile a:\n    f()\nelse:\n    pass\ntry:\n    f()\nexcept E:\n    g()\nelse:\n    pass\n";
    assert_eq!(run(empty_else_block, source).len(), 4);
    assert!(run(empty_else_block, "if a:\n    pass\nelse:\n    f()\n").is_empty());
}

#[test]
fn a_broad_type_is_found_in_any_part_of_a_tuple() {
    assert_eq!(values("try:\n    f()\nexcept (Exception, KeyError):\n    return 1\n").len(), 1);
    assert_eq!(values("try:\n    f()\nexcept (KeyError, Exception):\n    return 1\n").len(), 1);
}

#[test]
fn a_part_that_calls_something_names_no_type() {
    assert!(values("try:\n    f()\nexcept pick(Exception):\n    return 1\n").is_empty());
    assert!(values("try:\n    f()\nexcept (pick(Exception), KeyError):\n    return 1\n").is_empty());
}

#[test]
fn a_bound_name_is_read_only_by_its_own_name_or_a_braced_f_string() {
    assert_eq!(values("try:\n    f()\nexcept Exception as e:\n    return g()\n").len(), 1);
    assert_eq!(values("try:\n    f()\nexcept Exception as e:\n    return \"{e}\"\n").len(), 1);
}
