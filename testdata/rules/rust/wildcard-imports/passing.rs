use std::collections::HashMap;

pub fn make() -> HashMap<i32, i32> {
    HashMap::new()
}

pub enum Kind {
    Small,
    Large,
}

pub fn weight(kind: Kind) -> u32 {
    use self::Kind::*;
    match kind {
        Small => 1,
        Large => 2,
    }
}

pub use shapes::*;
pub(crate) use inner::*;
use tools::prelude::*;

#[cfg(test)]
mod tests {
  use super::*;
}

#[cfg(all(test, not(loom)))]
mod loom_free_tests {
  use super::*;
}

#[cfg(all(not(loom), test))]
mod other_tests {
  use super::*;
}

#[cfg(any(test, fuzzing))]
pub(crate) mod tests {
  use super::*;
}

// use std::collections::*;
pub const WARD_1032_IN_A_STRING: &str = r##"use std::collections::*;"##;

use preludes::shapes::*;
use crate::test_prelude_two::all::*;
