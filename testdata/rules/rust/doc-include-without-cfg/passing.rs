#![cfg_attr(doc, doc = include_str!("../README.md"))]

#[doc = "plain documentation"]
pub struct Documented;

// #![doc = include_str!("../README.md")]
const TEXT: &str = "#![doc = include_str!(\"../README.md\")]";
