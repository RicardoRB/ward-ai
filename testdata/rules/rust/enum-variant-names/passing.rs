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

// A pub enum is part of the crate's interface: its variant names are not for this rule to rename.
pub enum Exported {
    ExportedA,
    ExportedB,
}

pub enum Letter {
    LetterA,
    LetterB,
    LetterC,
}
