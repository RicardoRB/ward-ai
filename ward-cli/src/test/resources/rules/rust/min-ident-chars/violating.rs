pub fn a(q: u32, i: u32) -> u32 {
    let k = 1;
    q + i + k
}

pub struct S {
    f: u32,
}

pub enum E {
    A,
    Bb,
}

pub const C: u32 = 1;

pub mod b {
    pub fn s() {}
}

pub type V = u32;

pub trait T {
    fn m(&self, p: u32);
}

pub fn c() {
    let d = |p: u32| p;
    let _ = d(1);
    for q in 0..2 {
        let _ = q;
    }
}

use std::fmt::Debug as D;
