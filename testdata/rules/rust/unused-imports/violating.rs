use std::collections::HashMap;
use std::fmt::{self, Display as Shown};
use std::io::{Read, Write};
use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc as Shared;

pub fn run() {}

pub fn count(items: &[u8]) -> usize {
    let seen: HashSet<u8> = items.iter().copied().collect();
    seen.len()
}

pub fn lookup(map: &BTreeMap<u8, u8>) -> usize {
    map.len()
}
use std::cell::RefCell;
use std::sync::Mutex;

macro_rules! shared {
    () => {
        ::std::cell::RefCell::new(0)
    };
}

pub fn absolute_in_an_unknown_macro() {
    unknown!(::std::sync::Mutex::new(0));
}

use std::time::Duration;

#[cfg(target_os = "none")]
mod platform {
    pub fn go() {}
}

#[cfg(not(target_os = "none"))]
mod platform {
    use std::rc::Weak;

    pub fn go() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t() {
        let _ = Duration::ZERO;
    }
}

mod held_but_unnamed {
    pub(crate) struct Unnamed;
}

use held_but_unnamed::Unnamed;

#[cfg(feature = "full")]
pub fn unfeatured() {}
