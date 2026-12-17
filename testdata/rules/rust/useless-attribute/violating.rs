#[allow(dead_code)]
use std::fmt;

#[warn(clippy::too_many_arguments)]
use std::io;

pub fn show(value: &dyn fmt::Debug, sink: &mut dyn io::Write) {
    let _ = (value, sink);
}
