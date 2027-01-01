//! Which values that a macro writes with `Debug` the lowering marks as escaped, for the values no
//! taint fixture can show, such as a parameter.

mod flow_support;

use flow_support::graphs;

/// How many values the macros of `source` are marked to write escaped.
fn marked(source: &str) -> usize {
    graphs(source)
        .iter()
        .flat_map(|graph| graph.blocks())
        .flat_map(|block| block.sites.iter())
        .filter(|site| site.name == "<debug-written>")
        .map(|site| site.arguments.len())
        .sum()
}

#[test]
fn the_parameter_of_a_closure_that_takes_an_error_is_not_marked() {
    for method in ["map_err", "inspect_err", "unwrap_or_else", "or_else"] {
        assert_eq!(marked(&format!("fn f(r: R) {{ r.{method}(|e| error!(\"{{e:?}}\")); }}")), 0, "{method}");
    }
    assert!(marked("fn f(r: R) { r.map(|e| error!(\"{e:?}\")); }") > 0);
    assert!(marked("fn f(r: R) { r.or_insert_with(|e| error!(\"{e:?}\")); }") > 0);
}

#[test]
fn a_parameter_of_an_error_type_is_not_marked() {
    for written in ["MyError", "&anyhow::Report", "Box<dyn std::error::Error>"] {
        assert_eq!(marked(&format!("fn f(e: {written}) {{ error!(\"{{:?}}\", e); }}")), 0, "{written}");
    }
    assert_eq!(marked("fn f(e: &str) { error!(\"{:?}\", e); }"), 1);
}

#[test]
fn a_hand_written_debug_is_not_marked_through_self() {
    let block = "fn show(&self) { error!(\"{self:?}\"); } }";
    let written = "impl fmt::Debug for Raw { fn fmt(&self) {} }";
    assert_eq!(marked(&format!("{written}\nimpl Raw {{ {block}")), 0);
    assert_eq!(marked(&format!("impl Plain {{ {block}")), 1);
}

#[test]
fn only_an_unknown_macro_makes_a_raw_value() {
    for made in ["anyhow!(\"a\")", "eyre::eyre!(\"a\")"] {
        assert_eq!(marked(&format!("fn f() {{ let v = {made}; error!(\"{{v:?}}\"); }}")), 0, "{made}");
    }
    for made in ["format!(\"a\")", "vec![1]", "env!(\"A\")", "concat!(\"a\")", "other()"] {
        assert_eq!(marked(&format!("fn f() {{ let v = {made}; error!(\"{{v:?}}\"); }}")), 1, "{made}");
    }
}

#[test]
fn self_follows_every_impl_around_the_function() {
    let show = "fn show(&self) { error!(\"{self:?}\"); }";
    let inside = |outer: &str, inner: &str| format!("impl {outer} {{ fn a(&self) {{ impl {inner} {{ {show} }} }} }}");
    assert_eq!(marked(&inside("MyError", "Plain")), 0);
    assert_eq!(marked(&inside("Plain", "fmt::Display for MyError")), 0);
    assert_eq!(marked(show), 1);
    assert_eq!(marked(&format!("{show}\nimpl MyError {{}}")), 1);
}
