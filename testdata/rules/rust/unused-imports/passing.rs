use std::collections::HashMap;
use std::fmt::{self, Display as Shown};
use std::io::{Read, Write};
pub use std::path::PathBuf;
use std::sync::Arc as _;
use std::rc::*;
use std::future::Future;
use std::os::fd::{AsRawFd, FromRawFd};
use std::io::IsTerminal;

pub fn run(map: &HashMap<u8, u8>, value: &dyn Shown) -> fmt::Result {
    let _ = (map, value);
    Ok(())
}

// use std::cell::Cell;
pub const TEXT: &str = "use std::cell::Cell;";
