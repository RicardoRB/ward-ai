pub enum Mode {
    Fast,
    Slow,
}

pub enum Kind {
    Read,
    WriteOnly,
    Execute,
}

pub enum Pair {
    FirstOne,
    SecondOne,
}

pub fn text() -> &'static str {
    // enum Mode { ModeFast, ModeSlow }
    "enum Mode { ModeFast, ModeSlow }"
}
