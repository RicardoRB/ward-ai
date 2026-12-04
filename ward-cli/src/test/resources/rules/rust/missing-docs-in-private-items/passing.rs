//! Crate docs.

/// Documented.
fn documented() {}

pub fn public() {}

#[doc = "attribute docs"]
fn attribute() {}

/** Block docs. */
fn block() {}

#[doc(hidden)]
fn hidden() {}

#[test]
fn check() {}

#[cfg(test)]
mod tests {
    fn q() {}
}

fn main() {}

/// Documented.
pub struct Open {
    pub shown: u8,
}

/// Documented.
trait Walker {
    /// Documented.
    fn walk(&self);
}

impl Walker for Open {
    fn walk(&self) {}
}

pub trait Public {
    fn go(&self);
}

/// Documented.
struct Quiet;

impl Quiet {
    /// Documented.
    fn run(&self) {}
}

/// Documented.
enum Choice {
    /// Documented.
    First,
}

mod documented_inside {
    //! The documentation sits inside the module.

    /// Documented.
    pub fn f() {}
}
