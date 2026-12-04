#![cfg_attr(doc, doc = include_str!("expected.txt"))]

#[cfg_attr(doc, doc = include_str!("expected.txt"))]
pub fn first() {}

#[doc = "plain"]
pub fn second() {}
