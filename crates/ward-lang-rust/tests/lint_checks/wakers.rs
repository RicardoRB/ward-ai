//! `rust-manual-noop-waker` on parsed Rust code: which hand-written `Wake` impls do nothing and own nothing.

use crate::support::{reported, sure};

const CHECK: &str = "rust-manual-noop-waker";
const IMPORT: &str = "use std::task::Wake;\n";
const EMPTY_IMPL: &str = "impl Wake for W {\n    fn wake(self: Arc<Self>) {}\n}\n";

fn with_struct(declaration: &str) -> String {
    format!("{IMPORT}{declaration}\n{EMPTY_IMPL}")
}

#[test]
fn an_imported_wake_impl_whose_methods_are_empty_is_reported_at_the_trait_path() {
    let source = with_struct("struct W;");
    assert_eq!(sure(CHECK, &source), ["3:6"]);
}

#[test]
fn the_trait_may_be_named_by_a_path_that_ends_in_task_wake_without_an_import() {
    let source = "struct W;\nimpl std::task::Wake for W {\n    fn wake(self: Arc<Self>) {}\n}\n";
    assert_eq!(sure(CHECK, source), ["2:6"]);
    let bare = format!("struct W;\n{EMPTY_IMPL}");
    assert!(reported(CHECK, &bare).is_empty());
    let other = "struct W;\nimpl other::Wake for W {\n    fn wake(self: Arc<Self>) {}\n}\n";
    assert!(reported(CHECK, other).is_empty());
}

#[test]
fn an_import_of_wake_from_another_module_does_not_count() {
    let source = format!("use other::Wake;\nstruct W;\n{EMPTY_IMPL}");
    assert!(reported(CHECK, &source).is_empty());
    let only_task = format!("use std::task::Context;\nstruct W;\n{EMPTY_IMPL}");
    assert!(reported(CHECK, &only_task).is_empty());
    let grouped = format!("use std::task::{{Context, Wake}};\nstruct W;\n{EMPTY_IMPL}");
    assert_eq!(reported(CHECK, &grouped).len(), 1);
}

#[test]
fn an_impl_with_a_body_that_does_something_or_without_methods_is_not_reported() {
    let busy = format!("{IMPORT}struct W;\nimpl Wake for W {{\n    fn wake(self: Arc<Self>) {{ count(); }}\n}}\n");
    assert!(reported(CHECK, &busy).is_empty());
    let one_busy = format!("{IMPORT}struct W;\nimpl Wake for W {{\n    fn wake(self: Arc<Self>) {{}}\n    fn wake_by_ref(self: &Arc<Self>) {{ count(); }}\n}}\n");
    assert!(reported(CHECK, &one_busy).is_empty());
    let bare = format!("{IMPORT}struct W;\nimpl Wake for W {{}}\n");
    assert!(reported(CHECK, &bare).is_empty());
}

#[test]
fn a_comment_in_an_empty_body_keeps_it_empty_and_every_method_must_be_empty() {
    let commented = format!("{IMPORT}struct W;\nimpl Wake for W {{\n    fn wake(self: Arc<Self>) {{ /* nothing */ }}\n    fn wake_by_ref(self: &Arc<Self>) {{}}\n}}\n");
    assert_eq!(reported(CHECK, &commented).len(), 1);
}

#[test]
fn a_type_with_fields_or_a_drop_impl_owns_state_and_is_left_out() {
    for declaration in ["struct W { count: u32 }", "struct W(u32);", "struct W<T> { value: T }"] {
        assert!(reported(CHECK, &with_struct(declaration)).is_empty(), "{declaration}");
    }
    for declaration in ["struct W;", "struct W {}"] {
        assert_eq!(reported(CHECK, &with_struct(declaration)).len(), 1, "{declaration}");
    }
    let dropped = format!("{}impl Drop for W {{\n    fn drop(&mut self) {{}}\n}}\n", with_struct("struct W;"));
    assert!(reported(CHECK, &dropped).is_empty());
}

#[test]
fn a_struct_of_another_name_does_not_decide_whether_the_waker_owns_state() {
    let source = with_struct("struct W;\nstruct Other { count: u32 }\nstruct Wide { count: u32 }");
    assert_eq!(reported(CHECK, &source).len(), 1);
    let dropped_other = format!("{}impl Drop for Other {{\n    fn drop(&mut self) {{}}\n}}\n", with_struct("struct W;\nstruct Other;"));
    assert_eq!(reported(CHECK, &dropped_other).len(), 1);
}

#[test]
fn an_arc_the_file_keeps_hides_the_waker_but_a_converted_one_does_not() {
    let kept = format!("{}fn test() {{\n    let waker = Arc::new(W);\n    drop(waker);\n}}\n", with_struct("struct W;"));
    assert!(reported(CHECK, &kept).is_empty());
    let converted = format!("{}fn make() -> Waker {{\n    Arc::new(W).into()\n}}\n", with_struct("struct W;"));
    assert_eq!(reported(CHECK, &converted).len(), 1);
}

#[test]
fn any_other_mention_of_the_type_keeps_it_apart() {
    let named = format!("{}fn use_it(w: W) {{}}\n", with_struct("struct W;"));
    assert!(reported(CHECK, &named).is_empty());
    let in_another_impl = format!("{}impl Tr for Other {{\n    fn f() {{ W; }}\n}}\n", with_struct("struct W;"));
    assert!(reported(CHECK, &in_another_impl).is_empty());
}

#[test]
fn the_impls_of_the_type_are_not_mentions_of_it() {
    let source = format!("{}impl W {{\n    fn new() -> Self {{ W }}\n}}\n", with_struct("struct W;"));
    assert!(reported(CHECK, &source).is_empty());
    let display = format!("{}impl Display for W {{\n    fn fmt(&self) {{}}\n}}\n", with_struct("struct W;"));
    assert_eq!(reported(CHECK, &display).len(), 1);
}

#[test]
fn each_impl_is_judged_by_its_own_type_and_a_where_clause_does_not_change_it() {
    let source = format!("{IMPORT}struct A;\nstruct B {{ count: u32 }}\nimpl Wake for A {{\n    fn wake(self: Arc<Self>) {{}}\n}}\nimpl Wake for B {{\n    fn wake(self: Arc<Self>) {{}}\n}}\n");
    assert_eq!(sure(CHECK, &source), ["4:6"]);
    let clause = format!("{IMPORT}struct A;\nimpl Wake for A\nwhere\n    A: Send,\n{{\n    fn wake(self: Arc<Self>) {{}}\n}}\n");
    assert_eq!(reported(CHECK, &clause).len(), 1);
}
