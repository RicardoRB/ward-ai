//! Rust: each form is a whole item.

use crate::support::{Forms, examples_of};
use ward_frontend::infrastructure::rust::RustFrontend;

/// Forms beside the examples of the parser's repairs that need one of them.
const EXTRA: &[&str] = &[
    // `break` and `return` before what also continues an expression.
    "fn broken() -> u8 { loop { break (x).min(y); } }",
    "fn labelled() { 'a: loop { break 'a [1, 2]; } }",
    "fn negated() { loop { break -x + 1; } }",
    "fn returned() -> F { return || 1; }",
    "fn refs() { return &&x; }",
    "fn range() { return ..=9; }",
    "fn closure_break() { loop { break |x| x; } }",
    // Macros named as primitive types, also inside the arguments of a macro.
    "fn primitive() { let a = u8!(1); str![b]; }",
    "fn inside() { assert!(matches!(i32!(x), _)); log!(loop { break (a).b(); }); }",
    // Extern blocks.
    "extern \"C\" { pub type Opaque; pub(crate) type Other; }",
    "unsafe extern \"C\" { safe fn alarm(); safe static LIMIT: u8; }",
    // Tuple-struct fields by index.
    "fn indexed(s: S) { let S { 0: x, 1: _ } = s; }",
    // Outer attributes and `dyn` lifetimes that the grammar has no place for.
    "fn field_attribute(s: S) { let S { #[cfg(a)] x, .. } = s; }",
    "fn closure_attribute() { let f = |#[allow(a)] x: u8| x; }",
    "fn expression_attribute() { let x = #[rustfmt::skip] [1, 2]; let y = a + #[cfg(b)] 2; }",
    "fn lifetime(a: &dyn 'static + Send) -> Box<dyn 'a + Sync> { todo!() }",
    // Ranges the builder regroups.
    "fn regrouped() { let a = ..=x; let b = a..*c; }",
    "fn statement_macro() { m! {} (x).await; }",
];

const USUAL: &[&str] = &[
    "fn plain() { loop { break; } }",
    "fn valued() -> u8 { loop { break 1; } }",
    "fn labels() { 'outer: for i in 0..n { if i > 0 { break 'outer; } continue; } }",
    "fn either() -> bool { if a { return (b) || c; } return d && e; }",
    "#[derive(Debug, Clone)]\nstruct Attributed { #[serde(rename = \"a b\")] a: u8, pub safe: bool }",
    "#[cfg(test)]\nmod tests { #[test]\n fn safe() { let safe = 1; safe.to_string(); } }",
    "fn dynamic(a: Box<dyn Trait + Send + 'static>) -> &'static dyn Fn(u8) { todo!() }",
    "trait T { type A; fn a<'a>(&'a self) -> impl Iterator<Item = &'a u8>; }",
    "impl<T: ?Sized> S<T> { const N: usize = u8::MAX as usize; fn get(&self) -> &T { &self.0 } }",
    "fn matching(a: (u8, u8)) { match a { (0, x) | (x, 0) if x > 0 => {} S { x: 0, .. } => (), _ => unreachable!(\"break (x)\") } }",
    "fn words() { let s = r#\"break (x) return || u8!(1) #[a] dyn 'a +\"#; // break (x)\n }",
    "extern \"C\" { fn abs(a: i32) -> i32; static ERRNO: i32; }",
    "fn tuples(s: S) { let x = s.0 + s.1.0; S { 0: 1, 1: 2 }; }",
    "async fn waits() { a.await?; let b = async move { c.d().await }; }",
    "fn calls() { let v = vec![1u8; 3]; println!(\"{}\", v.iter().map(|x| x + 1).sum::<u8>()); }",
    "pub(crate) unsafe fn raw(p: *const u8) -> u8 { unsafe { *p } }",
    "const fn generics<const N: usize>() -> [u8; N] where [(); N]: Sized { [0; N] }",
    "fn lets() { let Some(x) = y else { return; }; let c = -x * !x; if let Some(a) = b && a > 0 {} }",
];

fn forms<'a>(repaired: &'a [&'a str]) -> Forms<'a> {
    Forms {
        repaired,
        usual: USUAL,
        headers: &[],
        not_read: &[],
        other_tree: &[],
        not_read_together: &[],
        containers: &["crate"],
    }
}

fn repaired() -> Vec<&'static str> {
    [examples_of("rust"), EXTRA.to_vec()].concat()
}

#[test]
fn a_rust_repair_changes_only_its_own_form() {
    forms(&repaired()).assert_pairs(&RustFrontend::shape_text);
}

#[test]
fn every_rust_form_together_reads_as_each_alone() {
    forms(&repaired()).assert_together(&RustFrontend::shape_text);
}
