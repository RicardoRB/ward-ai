//! `rust-unconditional-recursion`, `rust-only-used-in-recursion` and `rust-self-only-used-in-recursion` on parsed Rust
//! code: which calls a function makes to itself, and which parameters only travel on to those calls.

use crate::support::{reported, sure, unsure};

const UNCONDITIONAL: &str = "rust-unconditional-recursion";
const PARAMETER: &str = "rust-only-used-in-recursion";
const SELF_VALUE: &str = "rust-self-only-used-in-recursion";

#[test]
fn a_free_function_that_calls_itself_first_is_a_sure_finding_at_the_call() {
    let source = "fn walk(n: u32) {\n    walk(n);\n}\n";
    assert_eq!(sure(UNCONDITIONAL, source), ["2:5"]);
    assert!(unsure(UNCONDITIONAL, source).is_empty());
}

#[test]
fn a_call_in_a_let_initializer_a_tail_or_a_return_counts() {
    assert_eq!(reported(UNCONDITIONAL, "fn walk(n: u32) -> u32 {\n    let x = walk(n);\n    x\n}\n"), ["2:13"]);
    assert_eq!(reported(UNCONDITIONAL, "fn walk(n: u32) -> u32 {\n    walk(n)\n}\n"), ["2:5"]);
    assert_eq!(reported(UNCONDITIONAL, "fn walk(n: u32) -> u32 {\n    return walk(n);\n}\n"), ["2:12"]);
}

#[test]
fn a_call_after_a_statement_that_can_end_the_function_is_not_reported() {
    for escape in ["if n == 0 { return 0; }", "let x = n?;", "match n { _ => {} }", "while n > 0 { break; }", "for _ in 0..n { continue; }", "loop { break; }", "let ok = n > 0 && n < 5;", "let ok = n > 0 || n < 5;", "let f = |a: u32| a;", "return;"] {
        let source = format!("fn walk(n: u32) -> u32 {{\n    {escape}\n    walk(n)\n}}\n");
        assert!(reported(UNCONDITIONAL, &source).is_empty(), "{escape}");
    }
}

#[test]
fn a_call_after_a_plain_statement_or_a_comment_is_reported() {
    let source = "fn walk(n: u32) -> u32 {\n    let x = 1;\n    // go on\n    walk(n)\n}\n";
    assert_eq!(reported(UNCONDITIONAL, source), ["4:5"]);
}

#[test]
fn a_call_whose_arguments_can_end_the_function_is_not_reported() {
    assert!(reported(UNCONDITIONAL, "fn walk(n: u32) -> u32 {\n    walk(n?)\n}\n").is_empty());
    assert!(reported(UNCONDITIONAL, "fn walk(n: u32) -> u32 {\n    walk(if n > 0 { 1 } else { 2 })\n}\n").is_empty());
}

#[test]
fn a_call_of_another_function_is_not_reported() {
    assert!(reported(UNCONDITIONAL, "fn walk(n: u32) {\n    other(n);\n}\n").is_empty());
    assert!(reported(UNCONDITIONAL, "fn walk(n: u32) {\n    a::walk(n);\n}\n").is_empty());
}

#[test]
fn a_method_calls_itself_by_self_or_by_the_self_path_and_is_sure_of_it() {
    let source = "struct S;\nimpl S {\n    fn go(&self) {\n        self.go();\n    }\n    fn run() {\n        Self::run();\n    }\n}\n";
    assert_eq!(sure(UNCONDITIONAL, source), ["4:9", "7:9"]);
    assert!(reported(UNCONDITIONAL, "struct S;\nimpl S {\n    fn go() {\n        go();\n    }\n}\n").is_empty());
    assert!(reported(UNCONDITIONAL, "struct S;\nimpl S {\n    fn go(&self, o: &S) {\n        o.go();\n    }\n}\n").is_empty());
    assert!(reported(UNCONDITIONAL, "fn go(s: &S) {\n    self.go();\n}\n").is_empty());
}

#[test]
fn a_trait_default_method_that_calls_itself_is_only_a_guess() {
    let source = "trait T {\n    fn go(&self) {\n        self.go();\n    }\n}\n";
    assert_eq!(unsure(UNCONDITIONAL, source), ["3:9"]);
    assert!(sure(UNCONDITIONAL, source).is_empty());
}

#[test]
fn a_trait_impl_method_is_a_guess_and_only_for_a_type_without_an_inherent_method_of_that_name() {
    let source = "struct S;\ntrait T {\n    fn go(&self);\n}\nimpl T for S {\n    fn go(&self) {\n        self.go();\n    }\n}\n";
    assert_eq!(unsure(UNCONDITIONAL, source), ["7:9"]);
    assert!(sure(UNCONDITIONAL, source).is_empty());
    let shadowed = "struct S;\nimpl S {\n    fn go(&self) {}\n}\ntrait T {\n    fn go(&self);\n}\nimpl T for S {\n    fn go(&self) {\n        self.go();\n    }\n}\n";
    assert!(reported(UNCONDITIONAL, shadowed).is_empty());
    let unknown = "trait T {\n    fn go(&self);\n}\nimpl T for Elsewhere {\n    fn go(&self) {\n        self.go();\n    }\n}\n";
    assert!(reported(UNCONDITIONAL, unknown).is_empty());
}

#[test]
fn a_type_of_every_declaring_kind_counts_as_declared_by_the_file() {
    for declaration in ["struct S;", "struct S { a: u32 }", "struct S(u32);", "enum S { A }", "union S { a: u32 }"] {
        let source = format!("{declaration}\ntrait T {{\n    fn go(&self);\n}}\nimpl T for S {{\n    fn go(&self) {{\n        self.go();\n    }}\n}}\n");
        assert_eq!(unsure(UNCONDITIONAL, &source).len(), 1, "{declaration}");
    }
}

#[test]
fn an_impl_of_a_generic_trait_reports_only_a_call_that_passes_the_parameters_on_as_they_are() {
    let head = "struct S;\nimpl From<&str> for S {\n    fn from(text: &str) -> S {\n";
    let same = format!("{head}        Self::from(text)\n    }}\n}}\n");
    assert_eq!(unsure(UNCONDITIONAL, &same), ["4:9"]);
    let changed = format!("{head}        Self::from(&text[1..])\n    }}\n}}\n");
    assert!(reported(UNCONDITIONAL, &changed).is_empty());
    let swapped = "struct S;\nimpl Pair<u32> for S {\n    fn pair(a: u32, b: u32) -> S {\n        Self::pair(b, a)\n    }\n}\n";
    assert!(reported(UNCONDITIONAL, swapped).is_empty());
    let in_order = "struct S;\nimpl Pair<u32> for S {\n    fn pair(a: u32, b: u32) -> S {\n        Self::pair(a, b)\n    }\n}\n";
    assert_eq!(unsure(UNCONDITIONAL, in_order), ["4:9"]);
    let fewer = "struct S;\nimpl Pair<u32> for S {\n    fn pair(a: u32, b: u32) -> S {\n        Self::pair(a)\n    }\n}\n";
    assert!(reported(UNCONDITIONAL, fewer).is_empty());
}

#[test]
fn a_generic_trait_method_with_a_pattern_parameter_is_never_passed_on_as_it_is() {
    let source = "struct S;\nimpl From<(u32, u32)> for S {\n    fn from((a, b): (u32, u32)) -> S {\n        Self::from((a, b))\n    }\n}\n";
    assert!(reported(UNCONDITIONAL, source).is_empty());
}

#[test]
fn a_method_of_a_generic_trait_impl_that_takes_no_parameter_passes_none_on() {
    let source = "struct S;\nimpl Make<u32> for S {\n    fn make() -> S {\n        Self::make()\n    }\n}\n";
    assert_eq!(unsure(UNCONDITIONAL, source), ["4:9"]);
}

#[test]
fn a_generic_trait_declaration_only_counts_a_call_that_passes_the_parameters_on() {
    let source = "trait Make<T> {\n    fn make(value: u32) -> u32 {\n        Self::make(value)\n    }\n    fn other(value: u32) -> u32 {\n        Self::other(value + 1)\n    }\n}\n";
    assert_eq!(unsure(UNCONDITIONAL, source), ["3:9"]);
}

#[test]
fn a_free_function_inside_a_generic_impl_is_not_held_to_the_parameters() {
    let source = "struct S;\nimpl Make<u32> for S {\n    fn make() -> u32 {\n        fn inner(n: u32) -> u32 {\n            inner(n + 1)\n        }\n        1\n    }\n}\n";
    assert_eq!(sure(UNCONDITIONAL, source), ["5:13"]);
}

#[test]
fn a_parameter_that_only_travels_on_to_the_recursive_call_is_reported_at_its_binding() {
    let source = "fn count(n: u32, depth: u32) -> u32 {\n    if depth == 0 { n } else { count(n, depth - 1) }\n}\n";
    assert!(reported(PARAMETER, source).is_empty());
    let unused = "fn count(unused: u32, depth: u32) -> u32 {\n    if depth == 0 { 0 } else { count(unused, depth - 1) }\n}\n";
    assert_eq!(sure(PARAMETER, unused), ["1:10"]);
}

#[test]
fn a_parameter_used_anywhere_else_is_not_reported() {
    let used = "fn count(unused: u32, depth: u32) -> u32 {\n    if depth == 0 { unused } else { count(unused, depth - 1) }\n}\n";
    assert!(reported(PARAMETER, used).is_empty());
    let moved = "fn count(unused: u32, depth: u32) -> u32 {\n    if depth == 0 { 0 } else { count(unused + 1, depth - 1) }\n}\n";
    assert!(reported(PARAMETER, moved).is_empty());
    let other_place = "fn count(a: u32, b: u32) -> u32 {\n    if b == 0 { 0 } else { count(b, a) }\n}\n";
    assert!(reported(PARAMETER, other_place).is_empty());
    let never_called = "fn count(a: u32) -> u32 {\n    1\n}\n";
    assert!(reported(PARAMETER, never_called).is_empty());
}

#[test]
fn a_parameter_that_a_string_placeholder_reads_is_used() {
    for placeholder in ["{unused}", "{unused:?}"] {
        let source = format!("fn count(unused: u32, depth: u32) -> u32 {{\n    println!(\"{placeholder}\");\n    if depth == 0 {{ 0 }} else {{ count(unused, depth - 1) }}\n}}\n");
        assert!(reported(PARAMETER, &source).is_empty(), "{placeholder}");
    }
    let other = "fn count(unused: u32, depth: u32) -> u32 {\n    println!(\"{unused_x} {}\", 1);\n    if depth == 0 { 0 } else { count(unused, depth - 1) }\n}\n";
    assert_eq!(reported(PARAMETER, other), ["1:10"]);
}

#[test]
fn a_member_with_the_name_of_the_parameter_is_not_a_use_of_it() {
    let source = "fn count(unused: u32, depth: u32, p: P) -> u32 {\n    let x = p.unused;\n    let y = p.unused();\n    if depth == 0 { 0 } else { count(unused, depth - 1, p) }\n}\n";
    assert_eq!(reported(PARAMETER, source), ["1:10"]);
}

#[test]
fn a_parameter_starting_with_an_underscore_is_left_alone() {
    let source = "fn count(_unused: u32, depth: u32) -> u32 {\n    if depth == 0 { 0 } else { count(_unused, depth - 1) }\n}\n";
    assert!(reported(PARAMETER, source).is_empty());
}

#[test]
fn a_function_that_brings_its_own_name_into_scope_hides_the_recursion() {
    let tail = "    if depth == 0 { 0 } else { count(unused, depth - 1) }\n}\n";
    let head = "fn count(unused: u32, depth: u32) -> u32 {\n";
    for hiding in ["use other::count;", "fn count(x: u32) -> u32 { x }", "let count = 1;"] {
        assert!(reported(PARAMETER, &format!("{head}    {hiding}\n{tail}")).is_empty(), "{hiding}");
    }
    for harmless in ["use other::thing;", "fn helper(x: u32) -> u32 { x }", "let counter = 1;", "let (count, other) = (1, 2);"] {
        let source = format!("{head}    {harmless}\n{tail}");
        assert_eq!(reported(PARAMETER, &source).len(), 1, "{harmless}");
    }
}

#[test]
fn an_attribute_that_may_expand_the_body_stops_the_check() {
    let body = "fn count(unused: u32, depth: u32) -> u32 {\n    if depth == 0 { 0 } else { count(unused, depth - 1) }\n}\n";
    for attribute in ["#[inline]", "#[must_use]", "#[cfg(test)]", "#[allow(unused)]", "#[warn(unused)]", "#[deny(unused)]", "#[expect(unused)]", "#[doc = \"x\"]", "#[track_caller]", "#[deprecated]"] {
        assert_eq!(reported(PARAMETER, &format!("{attribute}\n{body}")).len(), 1, "{attribute}");
    }
    for attribute in ["#[tracing::instrument]", "#[instrument]", "#[async_recursion]"] {
        assert!(reported(PARAMETER, &format!("{attribute}\n{body}")).is_empty(), "{attribute}");
    }
}

#[test]
fn a_method_parameter_is_counted_after_self_and_is_called_by_self_or_the_self_path() {
    let by_self = "struct S;\nimpl S {\n    fn count(&self, unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { self.count(unused, depth - 1) }\n    }\n}\n";
    assert_eq!(sure(PARAMETER, by_self), ["3:21"]);
    let by_path = "struct S;\nimpl S {\n    fn count(&self, unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { Self::count(self, unused, depth - 1) }\n    }\n}\n";
    assert_eq!(sure(PARAMETER, by_path), ["3:21"]);
    let without_self = "struct S;\nimpl S {\n    fn count(&self, unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { Self::count(other, unused, depth - 1) }\n    }\n}\n";
    assert!(reported(PARAMETER, without_self).is_empty());
    let on_other = "struct S;\nimpl S {\n    fn count(&self, unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { other.count(unused, depth - 1) }\n    }\n}\n";
    assert!(reported(PARAMETER, on_other).is_empty());
}

#[test]
fn an_associated_function_is_called_by_the_self_path_only() {
    let by_path = "struct S;\nimpl S {\n    fn count(unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { Self::count(unused, depth - 1) }\n    }\n}\n";
    assert_eq!(sure(PARAMETER, by_path), ["3:14"]);
    let by_name = "struct S;\nimpl S {\n    fn count(unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { count(unused, depth - 1) }\n    }\n}\n";
    assert!(reported(PARAMETER, by_name).is_empty());
}

#[test]
fn an_impl_of_a_trait_is_called_by_the_trait_path_only() {
    let head = "struct S;\nimpl Tr for S {\n    fn count(&self, unused: u32, depth: u32) -> u32 {\n";
    let by_trait = format!("{head}        if depth == 0 {{ 0 }} else {{ Tr::count(self, unused, depth - 1) }}\n    }}\n}}\n");
    assert_eq!(sure(PARAMETER, &by_trait), ["3:21"]);
    let by_cast = format!("{head}        if depth == 0 {{ 0 }} else {{ <Self as Tr>::count(self, unused, depth - 1) }}\n    }}\n}}\n");
    assert_eq!(sure(PARAMETER, &by_cast), ["3:21"]);
    let by_self = format!("{head}        if depth == 0 {{ 0 }} else {{ self.count(unused, depth - 1) }}\n    }}\n}}\n");
    assert!(reported(PARAMETER, &by_self).is_empty());
    let by_other_path = format!("{head}        if depth == 0 {{ 0 }} else {{ Self::count(self, unused, depth - 1) }}\n    }}\n}}\n");
    assert!(reported(PARAMETER, &by_other_path).is_empty());
}

#[test]
fn a_trait_declaration_default_method_is_called_by_the_self_path() {
    let source = "trait Tr {\n    fn count(unused: u32, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { Self::count(unused, depth - 1) }\n    }\n}\n";
    assert_eq!(sure(PARAMETER, source), ["2:14"]);
}

#[test]
fn self_that_only_travels_on_to_the_recursive_call_is_reported_at_the_self_parameter() {
    let source = "struct S;\nimpl S {\n    fn count(&self, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { self.count(depth - 1) }\n    }\n}\n";
    assert_eq!(sure(SELF_VALUE, source), ["3:14"]);
    let by_path = "struct S;\nimpl S {\n    fn count(&self, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { Self::count(self, depth - 1) }\n    }\n}\n";
    assert_eq!(sure(SELF_VALUE, by_path), ["3:14"]);
}

#[test]
fn self_that_is_used_elsewhere_or_never_passed_on_is_not_reported() {
    let used = "struct S { n: u32 }\nimpl S {\n    fn count(&self, depth: u32) -> u32 {\n        if depth == 0 { self.n } else { self.count(depth - 1) }\n    }\n}\n";
    assert!(reported(SELF_VALUE, used).is_empty());
    let plain = "struct S;\nimpl S {\n    fn count(&self, depth: u32) -> u32 {\n        depth\n    }\n}\n";
    assert!(reported(SELF_VALUE, plain).is_empty());
}

#[test]
fn self_is_checked_in_inherent_impls_only_and_in_functions_of_an_impl_only() {
    let in_trait_impl = "struct S;\nimpl Tr for S {\n    fn count(&self, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { Tr::count(self, depth - 1) }\n    }\n}\n";
    assert!(reported(SELF_VALUE, in_trait_impl).is_empty());
    let in_trait = "trait Tr {\n    fn count(&self, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { self.count(depth - 1) }\n    }\n}\n";
    assert!(reported(SELF_VALUE, in_trait).is_empty());
    let free = "fn count(depth: u32) -> u32 {\n    if depth == 0 { 0 } else { count(depth - 1) }\n}\n";
    assert!(reported(SELF_VALUE, free).is_empty());
}

#[test]
fn a_plain_function_of_a_trait_impl_nested_in_a_method_is_reported_on_its_own() {
    let source = "struct S;\nimpl S {\n    fn outer(&self) {\n        fn count(unused: u32, depth: u32) -> u32 {\n            if depth == 0 { 0 } else { count(unused, depth - 1) }\n        }\n    }\n}\n";
    assert_eq!(sure(PARAMETER, source), ["4:18"]);
}

#[test]
fn a_self_parameter_with_an_attribute_that_may_expand_the_body_is_left_alone() {
    let source = "struct S;\nimpl S {\n    #[instrument]\n    fn count(&self, depth: u32) -> u32 {\n        if depth == 0 { 0 } else { self.count(depth - 1) }\n    }\n}\n";
    assert!(reported(SELF_VALUE, source).is_empty());
}
