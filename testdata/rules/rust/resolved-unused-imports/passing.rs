use std::collections::HashMap;
use std::fmt::Write as _;
use std::fmt::Write;
use std::collections::BTreeMap as Ordered;
use std::sync::Arc;

pub use std::rc::Rc;

mod child;

pub fn render(map: &HashMap<u8, u8>) -> String {
    let mut out = String::new();
    out.write_str("map").unwrap();
    let _ordered: Option<Ordered<u8, u8>> = None;
    out + &map.len().to_string() + &child::shared_value().to_string()
}
