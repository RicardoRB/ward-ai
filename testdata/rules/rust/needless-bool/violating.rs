pub fn pick(c: bool) -> bool {
    if c { true } else { false }
}

pub fn negated(c: bool) -> bool {
    if c { false } else { true }
}

pub fn early(c: bool) -> bool {
    if c { return true; } else { return false; }
}

pub fn early_negated(c: bool) -> bool {
    if c {
        return false
    } else {
        return true
    }
}

pub fn statement(c: bool) {
    let _kept = 1;
    if c { true } else { false };
}

pub fn same(c: bool) -> bool {
    if c { true } else { true }
}
