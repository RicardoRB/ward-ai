use std::collections::*;

pub fn make() -> HashMap<i32, i32> {
    HashMap::new()
}

use util::{helper, *};

mod m {
  use super::*;
}

#[cfg(any(test, feature = "extra"))]
mod maybe_tests {
  use super::*;
}

use preload::shapes::*;

use interprelude_data::types::*;
