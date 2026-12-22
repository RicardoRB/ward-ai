use super::{BRANCHES, Batch, CLONE, ITER_CLONED, Want};

#[test]
fn a_clone_of_a_parameter_nothing_reads_again_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> Vec<u8> { v.clone() }";
    b.yes(source, "v.clone()", CLONE);
    b.run();
}

#[test]
fn only_the_last_clone_of_a_local_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); let b = v.clone(); a.len() + b.len() }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_of_a_binding_made_by_let_is_noted_after_the_let() {
    let mut b = Batch::new();
    let source = "pub fn f() -> Vec<u8> { let v = vec![1u8]; v.clone() }";
    b.yes(source, "v.clone()", CLONE);
    let touching = "pub fn f() -> Vec<u8> { let v = vec![1u8];v.clone() }";
    b.yes(touching, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_in_each_branch_of_an_if_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(c: bool, v: Vec<u8>) -> Vec<u8> { if c { v.clone() } else { v.clone() } }";
    b.yes_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_in_an_else_if_chain_is_noted_in_every_branch() {
    let source = "pub fn f(c: u8, v: Vec<u8>) -> Vec<u8> { if c == 0 { v.clone() } else if c == 1 { v.clone() } else { v.clone() } }";
    let mut b = Batch::new();
    for nth in 0..BRANCHES {
        b.yes_nth(source, "v.clone()", nth, CLONE);
    }
    b.run();
}

#[test]
fn a_clone_before_an_if_is_not_noted_when_a_branch_clones_again() {
    let mut b = Batch::new();
    let source = "pub fn f(c: bool, v: Vec<u8>) -> usize { let a = v.clone(); let b = if c { v.clone() } else { Vec::new() }; a.len() + b.len() }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.run();
}

#[test]
fn a_clone_in_the_then_branch_is_followed_by_a_clone_after_the_if() {
    let mut b = Batch::new();
    let source = "pub fn f(c: bool, v: Vec<u8>) -> usize { let a = if c { v.clone() } else { Vec::new() }; let b = v.clone(); a.len() + b.len() }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_in_each_arm_of_a_match_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(n: u8, v: Vec<u8>) -> Vec<u8> { match n { 0 => v.clone(), _ => v.clone() } }";
    b.yes_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_in_a_match_guard_is_followed_by_the_arms() {
    let mut b = Batch::new();
    let source = "pub fn f(n: u8, v: Vec<u8>) -> Vec<u8> { match n { 0 if v.clone().is_empty() => Vec::new(), _ => v.clone() } }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.run();
}

#[test]
fn a_local_that_is_also_read_is_not_cloned_redundantly() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); a.len() + v.len() }";
    b.no(source, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_local_that_is_moved_after_its_clone_is_not_cloned_redundantly() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); drop(v); a.len() }";
    b.no(source, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_in_a_loop_is_not_noted_by_the_syntax_walk() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let mut n = 0; for _ in 0..3 { n += v.clone().len(); } n }";
    b.no(source, "v.clone()", CLONE);
    let looping = "pub fn f(v: Vec<u8>) -> usize { let mut n = 0; while n < 3 { n += v.clone().len(); } n }";
    b.no(looping, "v.clone()", CLONE);
    let endless = "pub fn f(v: Vec<u8>) -> usize { loop { return v.clone().len(); } }";
    b.count(endless, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_in_a_closure_or_an_async_block_is_not_noted() {
    let mut b = Batch::new();
    let closure = "pub fn f(v: Vec<u8>) -> impl Fn() -> Vec<u8> { move || v.clone() }";
    b.no(closure, "v.clone()", CLONE);
    let later = "pub fn f(v: Vec<u8>) -> impl std::future::Future<Output = Vec<u8>> { async move { v.clone() } }";
    b.no(later, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_binding_made_inside_a_loop_is_cloned_once_for_each_pass() {
    let mut b = Batch::new();
    let source = "pub fn f() -> usize { let mut n = 0; for _ in 0..3 { let v = vec![1u8]; n += v.clone().len(); } n }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_reference_or_a_copy_value_is_not_noted() {
    let mut b = Batch::new();
    b.no("pub fn f(v: &Vec<u8>) -> Vec<u8> { v.clone() }", "v.clone()", CLONE);
    b.no("pub fn f(v: u8) -> u8 { v.clone() }", "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_whose_result_is_changed_needs_a_mutable_binding_to_be_moved() {
    let mut b = Batch::new();
    let immutable = "pub fn f(v: Vec<u8>) -> usize { let mut w = v.clone(); w.push(1); w.len() }";
    b.yes(immutable, "v.clone()", CLONE);
    let in_place = "pub fn f(v: Vec<u8>) { v.clone().push(1); }";
    b.no(in_place, "v.clone()", CLONE);
    let mutable = "pub fn f(mut v: Vec<u8>) { v.clone().push(1); }";
    b.count(mutable, "v.clone()", CLONE, 1);
    let borrowed = "pub fn f(v: Vec<u8>) { let r = &mut v.clone(); r.push(1); }";
    b.no(borrowed, "v.clone()", CLONE);
    let shared = "pub fn f(v: Vec<u8>) -> usize { let r = &v.clone(); r.len() }";
    b.yes(shared, "v.clone()", CLONE);
    let reading = "pub fn f(v: Vec<u8>) -> usize { v.clone().len() }";
    b.yes(reading, "v.clone()", CLONE);
    let argument = "fn g(v: Vec<u8>) -> usize { v.len() }\npub fn f(v: Vec<u8>) -> usize { g(v.clone()) }";
    b.yes(argument, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_of_a_binding_that_is_not_plain_or_is_named_in_text_is_left_to_the_flow() {
    let mut b = Batch::new();
    let by_reference = "pub fn f() -> Vec<u8> { let ref v = vec![1u8]; v.clone() }";
    b.no(by_reference, "v.clone()", CLONE);
    let captured = "pub fn f(v: Vec<u8>) -> Vec<u8> { println!(\"{v:?}\"); v.clone() }";
    b.count(captured, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_name_bound_twice_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> Vec<u8> { let v = vec![2u8]; v.clone() }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_pattern_binding_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(p: Option<Vec<u8>>) -> Vec<u8> { match p { Some(v) => v.clone(), None => Vec::new() } }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_before_the_binding_is_made_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "static v: [u8; 1] = [1];\npub fn f() -> Vec<u8> { let a = v.clone(); let v = vec![2u8]; v.clone() }";
    b.add(source, "v.clone()", 0, "v.clone()", CLONE, Want::Count(0));
    b.add(source, "v.clone()", 1, "v.clone()", CLONE, Want::Count(1));
    b.run();
}

#[test]
fn a_clone_with_an_argument_or_another_name_is_not_a_clone_of_the_local() {
    let mut b = Batch::new();
    let other = "pub fn f(v: Vec<u8>) -> Vec<u8> { v.to_vec() }";
    b.no(other, "v.to_vec()", CLONE);
    let qualified = "mod m { pub static v: Vec<u8> = Vec::new(); }\npub fn f() -> Vec<u8> { m::v.clone() }";
    b.no(qualified, "m::v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_of_a_field_is_noted_when_the_struct_is_not_read_again() {
    let mut b = Batch::new();
    let source = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8> }\npub fn f(s: S) -> Vec<u8> { s.a.clone() }";
    b.count(source, "s.a.clone()", CLONE, 1);
    let again = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.a.clone(); a.len() + s.a.len() }";
    b.no(again, "s.a.clone()", CLONE);
    let other = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.a.clone(); a.len() + s.b.len() }";
    b.count(other, "s.a.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_cloned_iterator_that_is_only_counted_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: &[String]) -> usize { v.iter().cloned().count() }";
    b.yes(source, "v.iter().cloned().count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_followed_by_a_closure_that_only_borrows_is_noted() {
    let mut b = Batch::new();
    for method in ["map", "for_each", "all", "any"] {
        let source = format!("pub fn f(v: &[String]) {{ let _ = v.iter().cloned().{method}(|s| s.is_empty()); }}");
        let call = format!("v.iter().cloned().{method}(|s| s.is_empty())");
        b.yes(&source, &call, ITER_CLONED);
    }
    b.run();
}

#[test]
fn a_cloned_iterator_with_a_closure_that_ignores_or_borrows_its_item_is_noted() {
    let mut b = Batch::new();
    let ignored = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|_| 1).count() }";
    b.yes(ignored, "v.iter().cloned().map(|_| 1)", ITER_CLONED);
    let twice = "pub fn f(v: &[String]) -> Vec<usize> { v.iter().cloned().map(|s| s.len() + s.len()).collect() }";
    b.yes(twice, "v.iter().cloned().map(|s| s.len() + s.len())", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_whose_closure_needs_the_owned_item_is_not_noted() {
    let mut b = Batch::new();
    let owned = "pub fn f(v: &[String]) -> Vec<Vec<u8>> { v.iter().cloned().map(|s| s.into_bytes()).collect() }";
    b.no(owned, "v.iter().cloned().map(|s| s.into_bytes())", ITER_CLONED);
    let returned = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().map(|s| s).collect() }";
    b.no(returned, "v.iter().cloned().map(|s| s)", ITER_CLONED);
    let mutable = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|mut s| { s.push('a'); s.len() }).count() }";
    b.no(mutable, "v.iter().cloned().map(|mut s| { s.push('a'); s.len() })", ITER_CLONED);
    let typed = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|s: String| s.len()).count() }";
    b.no(typed, "v.iter().cloned().map(|s: String| s.len())", ITER_CLONED);
    let shadowed = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|s| { let s = 1usize; s }).count() }";
    b.no(shadowed, "v.iter().cloned().map(|s| { let s = 1usize; s })", ITER_CLONED);
    let formatted = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().map(|s| format!(\"{s}\")).collect() }";
    b.no(formatted, "v.iter().cloned().map(|s| format!(\"{s}\"))", ITER_CLONED);
    let in_a_macro = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().map(|s| format!(\"{}\", s)).collect() }";
    b.no(in_a_macro, "v.iter().cloned().map(|s| format!(\"{}\", s))", ITER_CLONED);
    let pattern = "pub fn f(v: &[(String, u8)]) -> usize { v.iter().cloned().map(|(s, _)| s.len()).count() }";
    b.no(pattern, "v.iter().cloned().map(|(s, _)| s.len())", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_that_is_collected_or_of_copy_items_is_not_noted() {
    let mut b = Batch::new();
    let collected = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().collect() }";
    b.no(collected, "v.iter().cloned().collect()", ITER_CLONED);
    let last = "pub fn f(v: &[String]) -> Option<String> { v.iter().cloned().last() }";
    b.no(last, "v.iter().cloned().last()", ITER_CLONED);
    let copy = "pub fn f(v: &[u8]) -> usize { v.iter().cloned().count() }";
    b.no(copy, "v.iter().cloned().count()", ITER_CLONED);
    let two = "pub fn f(v: &[String]) -> bool { v.iter().cloned().all(|a| a.is_empty()) && v.iter().cloned().any(|a| a.is_empty()) }";
    b.yes(two, "v.iter().cloned().all(|a| a.is_empty())", ITER_CLONED);
    b.run();
}

#[test]
fn the_cloned_of_an_option_is_not_an_iterator_clone() {
    let mut b = Batch::new();
    let source = "pub fn f(o: Option<&String>) -> usize { o.cloned().map(|s| s.len()).unwrap_or(0) }";
    b.no(source, "o.cloned().map(|s| s.len())", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_of_an_unknown_type_is_not_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: &[Missing]) -> usize { v.iter().cloned().count() }";
    b.no(source, "v.iter().cloned().count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_method_that_is_not_the_iterators_is_not_noted() {
    let mut b = Batch::new();
    let source = "pub struct W(Vec<String>);\nimpl W { pub fn cloned(&self) -> std::vec::IntoIter<String> { self.0.clone().into_iter() } }\npub fn f(w: &W) -> usize { w.cloned().count() }";
    b.no(source, "w.cloned().count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_with_an_argument_is_not_the_iterator_method() {
    let mut b = Batch::new();
    let source = "pub struct W;\nimpl W { pub fn cloned(&self, _n: u8) -> std::vec::IntoIter<String> { Vec::new().into_iter() } }\npub fn f(w: &W) -> usize { w.cloned(1).count() }";
    b.no(source, "w.cloned(1).count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_clone_of_a_string_is_noted_but_a_clone_from_a_trait_the_project_names_clone_is_not() {
    let mut b = Batch::new();
    let library = "pub fn f(s: String) -> String { s.clone() }";
    b.yes(library, "s.clone()", CLONE);
    let own = "pub trait Clone { fn clone(&self) -> Self; }\npub struct Token(String);\nimpl Clone for Token { fn clone(&self) -> Self { Token(String::new()) } }\npub fn f(t: Token) -> Token { t.clone() }";
    b.no(own, "t.clone()", CLONE);
    b.run();
}
