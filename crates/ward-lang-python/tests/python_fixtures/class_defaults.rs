//! `mutable-class-default` and which base classes copy the defaults of their subclasses.
use super::common::project_lines;

fn reported(source: &str) -> Vec<String> {
    project_lines("mutable-class-default", &[("m.py", source)])
}

#[test]
fn a_base_named_like_a_model_of_another_library_does_not_copy_defaults() {
    assert_eq!(reported("from mylib import BaseModel\n\n\nclass A(BaseModel):\n    tags = []\n"), vec!["m.py:5"]);
}

#[test]
fn a_pydantic_name_that_is_not_a_model_does_not_copy_defaults() {
    assert_eq!(reported("from pydantic import ValidationError\n\n\nclass A(ValidationError):\n    tags = []\n"), vec!["m.py:5"]);
    assert!(reported("from pydantic import BaseModel\n\n\nclass A(BaseModel):\n    tags = []\n").is_empty());
}

#[test]
fn classes_that_derive_from_each_other_end_the_search() {
    assert_eq!(reported("class A(B):\n    tags = []\n\n\nclass B(A):\n    pass\n"), vec!["m.py:2"]);
}
