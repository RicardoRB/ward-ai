const LIMIT: u32 = 2 + 3;

fn total(a: u32, b: u32) -> Option<u32> {
    a.checked_add(b)
}

fn bits(a: u32) -> u32 {
    a & 0xff
}

fn notes() {
    let note = "a + b * c";
    // a + b * c
    let _ = note;
}
