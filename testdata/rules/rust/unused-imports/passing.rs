use std::collections::HashMap;
use std::fmt::{self, Display as Shown};
use std::io::{Read, Write};
pub use std::path::PathBuf;
use std::sync::Arc as _;
use std::rc::*;
use std::future::Future;
use std::os::fd::{AsRawFd, FromRawFd};
use std::io::IsTerminal;
use std::collections::BTreeMap as Ordered;
use std::sync::Arc;
use std::cmp::max;

mod child;

pub fn run(map: &HashMap<u8, u8>, value: &dyn Shown) -> fmt::Result {
    let _ = (map, value);
    Ok(())
}

// use std::cell::Cell;
pub const TEXT: &str = "use std::cell::Cell;";

use anyhow::{Context, Result};
use eyre::WrapErr;

pub fn load(path: &str) -> Result<String> {
    let text = std::fs::read_to_string(path).context("could not read the file")?;
    let again = std::fs::read_to_string(path).wrap_err("could not read it again")?;
    Ok(format!("{text}{again}"))
}

// Used by the module in the other file, through `super`.
pub fn ordered(map: Option<Ordered<u8, u8>>) -> usize {
    map.map_or(0, |m| m.len()) + child::shared_value()
}

// Used only inside a macro call.
pub fn biggest() -> i32 {
    assert_eq!(max(1, 2), 2);
    max(3, 4)
}

use std::cell::Cell;
use std::collections::VecDeque;

// A macro body that names the import bare may use it.
macro_rules! counter {
    () => {
        Cell::new(::std::primitive::u8::MAX)
    };
}

pub fn bare_in_an_unknown_macro() {
    unknown!(VecDeque::new(), ::std::mem::drop);
}

mod base {
    pub mod emoji {
        pub mod typing {
            pub fn active() {}
            pub fn closing() {}
        }
    }
}

// Each starts another `use`.
use base::emoji::typing;
pub use typing::{active, closing};

#[cfg(target_os = "none")]
mod platform {
    use std::fs::{File, OpenOptions};

    pub fn open(path: &str) {
        let _ = (File::open(path), OpenOptions::new());
    }
}

#[cfg(not(target_os = "none"))]
mod platform {
    pub fn open(_: &str) {}
}

// Used by the build without tests alone.
use std::time::Duration;

#[cfg(not(test))]
pub fn wait(_: Duration) {}

mod held_for_a_feature {
    pub(crate) struct Featured;
}

use held_for_a_feature::Featured;

#[cfg(feature = "full")]
pub fn featured() -> Featured {
    Featured
}
