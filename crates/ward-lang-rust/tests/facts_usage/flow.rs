use super::{collection, Batch, CLONE, ITER_CLONED, POINT, TRAIT_NAME, WRITE_LOCK, Want};

#[test]
fn the_last_clone_of_a_field_is_noted_by_the_flow_of_the_function() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); a.len()", 1);
    b.field("let a = s.a.clone(); a.len() + s.b.len()", 1);
    b.field("let a = s.a.clone(); a.len() + usize::from(s.k)", 1);
    b.run();
}

#[test]
fn a_clone_of_a_local_is_noted_by_the_syntax_walk_and_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); a.len() }";
    b.count(source, "v.clone()", CLONE, 2);
    b.run();
}

#[test]
fn a_clone_of_a_field_that_the_function_reads_again_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); a.len() + s.a.len()", 0);
    b.field("let a = s.a.clone(); a.len() + s.a.iter().count()", 0);
    b.field("let a = s.a.clone(); let t = s; a.len() + t.b.len()", 0);
    b.field("let a = s.a.clone(); drop(s.a); a.len()", 0);
    b.field_nth("let a = s.a.clone(); let b = s.a.clone(); a.len() + b.len()", 0, 0);
    b.field_nth("let a = s.a.clone(); let b = s.a.clone(); a.len() + b.len()", 1, 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_read_on_one_path_only_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); if c { return a.len() + s.a.len(); } a.len()", 0);
    b.field("let a = s.a.clone(); match c { true => s.a.len(), false => a.len() }", 0);
    b.field("let a = s.a.clone(); a.len() + usize::from(c) + if c { s.b.len() } else { 0 }", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_in_a_loop_is_not_noted() {
    let mut b = Batch::new();
    b.field("let mut n = 0; for _ in 0..3 { n += s.a.clone().len(); } n", 0);
    b.field("let mut n = 0; while n < 3 { n += s.a.clone().len(); } n", 0);
    b.run();
}

#[test]
fn a_clone_of_a_field_then_a_read_of_the_whole_in_a_branch_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); if c { let t = s; return t.b.len(); } a.len()", 0);
    b.run();
}

#[test]
fn a_clone_of_a_field_while_a_borrow_of_it_is_still_used_is_not_noted() {
    let mut b = Batch::new();
    b.field("let r = &s.a; let a = s.a.clone(); a.len() + r.len()", 0);
    b.field("let r = &s; let a = s.a.clone(); a.len() + r.b.len()", 0);
    b.field("let r = &s.a; let q = r; let a = s.a.clone(); a.len() + q.len()", 0);
    b.field("let it = s.a.iter(); let a = s.a.clone(); a.len() + it.count()", 0);
    b.field("let first: Vec<&u8> = s.a.iter().collect(); let a = s.a.clone(); a.len() + first.len()", 0);
    b.run();
}

#[test]
fn a_clone_of_a_field_while_a_borrow_of_another_field_is_used_is_noted() {
    let mut b = Batch::new();
    b.field("let r = &s.b; let a = s.a.clone(); a.len() + r.len()", 1);
    b.field("let r = &s.b; let n = r.len(); let a = s.a.clone(); a.len() + n", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_after_a_borrow_that_is_dead_is_noted() {
    let mut b = Batch::new();
    b.field("let r = &s.a; let n = r.len(); let a = s.a.clone(); a.len() + n", 1);
    b.field("let r = &s.a; let owned: Vec<u8> = r.to_vec(); let a = s.a.clone(); a.len() + owned.len()", 1);
    b.field("let r = &s.a; let q = r.len() + 1; let a = s.a.clone(); a.len() + q", 1);
    b.run();
}

#[test]
fn a_value_that_holds_a_borrow_and_is_dropped_after_the_clone_is_a_read() {
    let mut b = Batch::new();
    b.field("let first: Vec<&u8> = s.a.iter().collect(); let a = s.a.clone(); a.len()", 0);
    b.field("let first: Vec<&u8> = s.b.iter().collect(); let a = s.a.clone(); a.len()", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_of_a_reference_or_a_type_with_a_destructor_is_not_noted() {
    let mut b = Batch::new();
    let by_reference = format!("{POINT}pub fn f(s: &S) -> usize {{ s.a.clone().len() }}");
    b.count(&by_reference, "s.a.clone()", CLONE, 0);
    let guarded = format!("{POINT}impl Drop for S {{ fn drop(&mut self) {{}} }}\npub fn f(s: S) -> usize {{ s.a.clone().len() }}");
    b.count(&guarded, "s.a.clone()", CLONE, 0);
    let nested = format!("pub struct T {{ pub s: S }}\n{POINT}impl Drop for S {{ fn drop(&mut self) {{}} }}\npub fn f(t: T) -> usize {{ t.s.a.clone().len() }}");
    b.count(&nested, "t.s.a.clone()", CLONE, 0);
    let outer = format!("pub struct T {{ pub s: S }}\nimpl Drop for T {{ fn drop(&mut self) {{}} }}\n{POINT}pub fn f(t: T) -> usize {{ t.s.a.clone().len() }}");
    b.count(&outer, "t.s.a.clone()", CLONE, 0);
    let plain = format!("pub struct T {{ pub s: S }}\n{POINT}pub fn f(t: T) -> usize {{ t.s.a.clone().len() }}");
    b.count(&plain, "t.s.a.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_through_a_raw_pointer_or_a_box_is_not_noted() {
    let mut b = Batch::new();
    let boxed = format!("{POINT}pub fn f(s: Box<S>) -> usize {{ s.a.clone().len() }}");
    b.count(&boxed, "s.a.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_the_flow_does_not_order_like_the_source_is_not_noted() {
    let mut b = Batch::new();
    let closure = format!("{POINT}pub fn f(s: S) -> usize {{ let g = move || s.a.clone().len(); g() }}");
    b.count(&closure, "s.a.clone()", CLONE, 0);
    let nested = format!("{POINT}pub fn f(s: S) -> usize {{ fn g(s: S) -> usize {{ s.a.clone().len() }} g(s) }}");
    b.count(&nested, "s.a.clone()", CLONE, 1);
    let spread = format!("{POINT}pub fn f(s: S) -> S {{ S {{ a: s.a.clone(), ..s }} }}");
    b.count(&spread, "s.a.clone()", CLONE, 0);
    let in_macro = format!("{POINT}pub fn f(s: S) -> usize {{ vec![s.a.clone()].len() }}");
    b.count(&in_macro, "s.a.clone()", CLONE, 0);
    let block = format!("{POINT}pub fn f(s: S) -> usize {{ let b = unsafe {{ s.a.clone() }}; b.len() }}");
    b.count(&block, "s.a.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_in_a_body_that_suspends_is_not_noted_by_the_flow() {
    let mut b = Batch::new();
    let suspending = format!("{POINT}pub async fn f(s: S) -> usize {{ s.a.clone().len() }}");
    b.count(&suspending, "s.a.clone()", CLONE, 0);
    let waiting = format!("{POINT}pub async fn f(s: S) -> usize {{ let a = s.a.clone(); std::future::ready(()).await; a.len() }}");
    b.count(&waiting, "s.a.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_of_something_that_is_not_a_plain_place_is_not_noted_by_the_flow() {
    let mut b = Batch::new();
    let indexed = format!("{POINT}pub fn f(s: S, w: Vec<Vec<u8>>) -> usize {{ w[0].clone().len() + s.k as usize }}");
    b.count(&indexed, "w[0].clone()", CLONE, 0);
    let called = format!("{POINT}pub fn f(s: S) -> usize {{ make(&s).a.clone().len() }}\nfn make(s: &S) -> &S {{ s }}");
    b.count(&called, "make(&s).a.clone()", CLONE, 0);
    let qualified = format!("{POINT}mod m {{ pub static V: Vec<u8> = Vec::new(); }}\npub fn f() -> usize {{ m::V.clone().len() }}");
    b.count(&qualified, "m::V.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_whose_copy_is_changed_in_place_is_not_noted_for_an_immutable_field_owner() {
    let mut b = Batch::new();
    b.field("s.a.clone().push(1); 0", 0);
    b.field("s.a.clone().len()", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_of_a_reference_or_copy_type_is_not_noted() {
    let mut b = Batch::new();
    let copy = format!("{POINT}pub fn f(s: S) -> u8 {{ s.k.clone() }}");
    b.count(&copy, "s.k.clone()", CLONE, 0);
    let reference = "pub struct R<'a> { pub a: &'a Vec<u8> }\npub fn f(r: R<'_>) -> usize { r.a.clone().len() }";
    b.count(reference, "r.a.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_in_a_branch_of_the_flow_that_reads_the_field_again_later_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = if c { s.a.clone() } else { Vec::new() }; a.len() + s.a.len()", 0);
    b.field("let a = if c { s.a.clone() } else { Vec::new() }; a.len()", 1);
    b.run();
}

#[test]
fn an_overlapping_read_of_part_of_the_cloned_field_is_a_read() {
    let mut b = Batch::new();
    let nested = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.clone(); a.x.len() + s.t.x.len() }\nimpl Clone for T { fn clone(&self) -> T { T { x: self.x.clone(), y: self.y.clone() } } }";
    b.count(nested, "s.t.clone()", CLONE, 0);
    let apart = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.clone(); a.x.len() + s.u.len() }\nimpl Clone for T { fn clone(&self) -> T { T { x: self.x.clone(), y: self.y.clone() } } }";
    b.count(apart, "s.t.clone()", CLONE, 1);
    let inner = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.x.clone(); a.len() + s.t.y.len() }";
    b.count(inner, "s.t.x.clone()", CLONE, 1);
    let outer = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.x.clone(); let t = s.t; a.len() + t.y.len() }";
    b.count(outer, "s.t.x.clone()", CLONE, 0);
    b.run();
}

fn handed(callee: &str, call: &str) -> String {
    format!("{callee}\npub fn f() {{ let mut v = Vec::<u8>::new(); {call} }}")
}

#[test]
fn a_collection_handed_to_a_function_that_only_adds_to_it_is_never_read() {
    let mut b = Batch::new();
    let fill = "fn fill(out: &mut Vec<u8>) { out.push(1); out.extend([2]); }";
    b.collection(&handed(fill, "fill(&mut v);"), true);
    b.collection(&handed("fn fill(n: u8, out: &mut Vec<u8>) { out.push(n); }", "fill(1, &mut v);"), true);
    b.collection(&handed("mod m { pub fn fill(out: &mut Vec<u8>) { out.push(1); } }", "m::fill(&mut v);"), true);
    b.collection(&handed("struct W;\nimpl W { fn fill(&self, out: &mut Vec<u8>) { out.push(1); } }", "W.fill(&mut v);"), true);
    b.collection(&handed("struct W;\nimpl W { fn fill(out: &mut Vec<u8>) { out.push(1); } }", "W::fill(&mut v);"), true);
    b.collection(&handed("trait T { fn fill(&self, out: &mut Vec<u8>); }\nimpl T for u8 { fn fill(&self, out: &mut Vec<u8>) { out.push(1); } }", "1u8.fill(&mut v);"), true);
    b.collection(&handed("fn pairs(a: &mut Vec<u8>, out: &mut Vec<u8>) { out.push(1); }", "pairs(&mut Vec::new(), &mut v);"), true);
    b.collection(&handed("fn pairs(a: &mut Vec<u8>, out: &mut Vec<u8>) { a.push(1); out.len(); }", "pairs(&mut v, &mut Vec::new());"), true);
    b.run();
}

#[test]
fn a_collection_handed_to_a_function_that_reads_it_or_cannot_be_seen_is_read() {
    let mut b = Batch::new();
    b.collection(&handed("fn look(out: &mut Vec<u8>) -> usize { out.len() }", "look(&mut v);"), false);
    b.collection(&handed("fn mixed(out: &mut Vec<u8>) { out.push(1); out.pop(); }", "mixed(&mut v);"), false);
    b.collection(&handed("fn keep(out: &mut Vec<u8>) { out.push(1); drop(out); }", "keep(&mut v);"), false);
    b.collection(&handed("fn quiet(out: &mut Vec<u8>) { println!(\"{:?}\", out); out.push(1); }", "quiet(&mut v);"), false);
    b.collection(&handed("fn named(out: &mut Vec<u8>) { println!(\"{out:?}\"); out.push(1); }", "named(&mut v);"), false);
    b.collection(&handed("fn shadow(out: &mut Vec<u8>) { let out = 1u8; out.pow(2); }", "shadow(&mut v);"), false);
    b.collection(&handed("fn text(out: &mut String) { out.clear(); }", "text(&mut v);"), false);
    b.collection(&handed("fn shared(out: &Vec<u8>) -> usize { out.len() }", "shared(&mut v);"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "fill(&mut v); let r = &mut v;"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "fill(&v);"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "fill(v);"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "let c = |out: &mut Vec<u8>| out.push(1); c(&mut v);"), false);
    b.collection(&handed("struct W(Vec<u8>);", "let w = W(Vec::new()); let x = Some(&mut v);"), false);
    b.collection(&handed("trait T { fn fill(&self, out: &mut Vec<u8>); }\nimpl T for u8 { fn fill(&self, out: &mut Vec<u8>) { out.push(1); } }", "let t: &dyn T = &1u8; t.fill(&mut v);"), false);
    b.run();
}

#[test]
fn a_function_nested_in_a_function_is_read_on_its_own() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { fn g(v: Vec<u8>) -> usize { v.clone().len() } g(v) }";
    b.count(source, "v.clone()", CLONE, 2);
    b.run();
}

#[test]
fn a_clone_in_an_arm_before_the_guard_of_another_arm_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(n: u8, v: Vec<u8>) -> Vec<u8> { match n { 0 => v.clone(), 1 if v.clone().is_empty() => Vec::new(), _ => Vec::new() } }";
    b.add(source, "v.clone()", 0, "v.clone()", CLONE, Want::Count(1));
    b.add(source, "v.clone()", 1, "v.clone()", CLONE, Want::Count(2));
    b.run();
}

#[test]
fn a_clone_in_a_const_block_is_not_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = const { v.clone() }; a.len() }";
    b.count(source, "v.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_of_a_binding_with_an_at_pattern_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f() -> usize { let v @ (_, _) = (vec![1u8], 2u8); v.clone().1 as usize }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_cloned_iterator_with_other_closures_or_methods_is_judged_by_its_closure() {
    let mut b = Batch::new();
    let by_ref = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|ref s| s.len()).count() }";
    b.no(by_ref, "v.iter().cloned().map(|ref s| s.len())", ITER_CLONED);
    let unused = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|s| 1).count() }";
    b.yes(unused, "v.iter().cloned().map(|s| 1)", ITER_CLONED);
    let copied = "pub fn f(v: &[u8]) -> usize { v.iter().copied().count() }";
    b.no(copied, "v.iter().copied().count()", ITER_CLONED);
    let by_ref = "pub fn f(v: &[String]) -> usize { v.iter().by_ref().count() }";
    b.no(by_ref, "v.iter().by_ref().count()", ITER_CLONED);
    let by_method = "pub fn f(v: &[String]) -> usize { v.iter().cloned().filter(|s| s.is_empty()).count() }";
    b.no(by_method, "v.iter().cloned().filter(|s| s.is_empty())", ITER_CLONED);
    b.run();
}

#[test]
fn a_standard_lock_is_told_from_a_type_that_is_only_named_like_it() {
    let mut b = Batch::new();
    let own = "pub struct RwLock;\nimpl RwLock { pub fn write(&self) -> Result<String, ()> { Ok(String::new()) } }\npub fn f(l: &RwLock) -> usize { let g = l.write().unwrap(); g.len() }";
    b.no(own, "l.write()", WRITE_LOCK);
    b.run();
}

#[test]
fn a_trait_name_inside_a_string_or_next_to_an_unrelated_comment_is_still_unused() {
    let mut b = Batch::new();
    let body = "pub fn f(out: &mut Vec<u8>) { out.write_all(b\"x\").unwrap(); }";
    let string = format!("use std::io::Write;\n{body}\npub const NAME: &str = \"Write\";");
    b.yes_in(&string, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    let comment = format!("use std::io::Write;\n// the bytes go out\n{body}");
    b.yes_in(&comment, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    b.run();
}

const SHAPES: &str = "fn to_array(v: &Vec<u8>) -> [u8; 2] { [1, 2] }\nfn to_pair(v: &Vec<u8>) -> (u8, u8) { (1, 2) }\nfn to_unit(v: &Vec<u8>) {}\nfn to_boxed(v: &Vec<u8>) -> Box<[u8]> { Box::new([]) }\nfn to_count(v: &Vec<u8>) -> usize { 1 }\nfn to_owned(v: &Vec<u8>) -> Vec<u8> { Vec::new() }\nfn to_view(v: &Vec<u8>) -> &[u8] { v }\nfn to_wrapper(v: &Vec<u8>) -> Option<&u8> { v.first() }\nfn to_text_view(v: &Vec<u8>) -> &str { \"\" }\n";

#[test]
fn a_value_made_from_a_borrow_holds_it_only_when_its_type_can_hold_one() {
    let mut b = Batch::new();
    let plain = [("to_array(r)", "x.len()"), ("to_pair(r)", "usize::from(x.0)"), ("to_unit(r)", "usize::from(x == ())"), ("to_boxed(r)", "x.len()"), ("to_count(r)", "x"), ("to_owned(r)", "x.len()")];
    for (call, user) in plain {
        b.flow(SHAPES, &format!("let r = &s.a; let x = {call}; let a = s.a.clone(); a.len() + {user}"), 1);
    }
    let holding = [("to_view(r)", "x.len()"), ("to_wrapper(r)", "x.map_or(0, |n| usize::from(*n))"), ("to_text_view(r)", "x.len()")];
    for (call, user) in holding {
        b.flow(SHAPES, &format!("let r = &s.a; let x = {call}; let a = s.a.clone(); a.len() + {user}"), 0);
    }
    b.run();
}

#[test]
fn a_clone_of_a_field_in_an_async_or_const_block_or_a_static_is_not_noted() {
    let mut b = Batch::new();
    b.flow("", "let g = async { s.a.clone().len() }; 0", 0);
    b.flow("", "let g = const { s.a.clone().len() }; g", 0);
    b.add("static V: Vec<u8> = Vec::new();\npub fn f() -> usize { V.clone().len() }", "V.clone()", 0, "V.clone()", CLONE, Want::Count(0));
    b.run();
}

#[test]
fn a_name_captured_in_a_format_string_in_each_spelling_keeps_the_syntax_walk_silent() {
    let mut b = Batch::new();
    for spelled in ["{v}", "{v:?}", "{v:>4}", "{v }"] {
        let source = format!("pub fn f(v: Vec<u8>) -> Vec<u8> {{ println!(\"{spelled}\"); v.clone() }}");
        b.count(&source, "v.clone()", CLONE, 1);
    }
    let other = "pub fn f(v: Vec<u8>, vv: u8, v_: u8) -> Vec<u8> { println!(\"{vv} {v_}\"); v.clone() }";
    b.count(other, "v.clone()", CLONE, 2);
    b.run();
}

#[test]
fn a_collection_with_an_at_pattern_is_not_read_as_a_plain_binding() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1);").replace("let mut v =", "let mut v @ _ ="), false);
    b.run();
}

#[test]
fn a_clone_in_the_condition_of_an_if_is_followed_by_the_clones_of_its_branches() {
    let mut b = Batch::new();
    let in_else = "pub fn f(v: Vec<u8>) -> usize { if v.clone().is_empty() { 0 } else { v.clone().len() } }";
    b.add(in_else, "v.clone()", 0, "v.clone()", CLONE, Want::Count(0));
    b.add(in_else, "v.clone()", 1, "v.clone()", CLONE, Want::Count(2));
    let in_then = "pub fn f(v: Vec<u8>) -> usize { if v.clone().is_empty() { v.clone().len() } else { 0 } }";
    b.add(in_then, "v.clone()", 0, "v.clone()", CLONE, Want::Count(0));
    b.add(in_then, "v.clone()", 1, "v.clone()", CLONE, Want::Count(2));
    b.run();
}
