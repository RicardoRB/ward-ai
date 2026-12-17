#[inline]
pub fn outer_only() {
    let used = 1;
    let _ = used;
}

pub fn inner_only() {
    #![allow(unused_variables)]
    let unused = 1;
}

// #[inline] pub fn x() { #![allow(unused)] }
pub const TEXT: &str = "#[inline] fn x() { #![allow(unused)] }";
