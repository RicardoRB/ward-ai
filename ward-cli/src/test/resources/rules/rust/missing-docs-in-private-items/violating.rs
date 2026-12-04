/// Documented.
fn documented() {}

fn bare() {}

/// Documented.
struct Holder {
    field: u8,
    /// Documented.
    other: u8,
}

/// Documented.
enum Choice {
    First,
    /// Documented.
    Second,
}

/// Documented.
trait Walker {
    fn walk(&self);
}

/// Documented.
struct Unit;

impl Unit {
    fn run(&self) {}
}

const LIMIT: u8 = 1;

static LEVEL: u8 = 1;

type Alias = u8;

mod inner {
    fn deep() {}
}

macro_rules! make {
    () => {};
}

union Bits {
    a: u8,
}
