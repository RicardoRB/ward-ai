enum Kind {
    Plain,
    Named(u8),
}

pub fn codes() -> (u8, u8) {
    let a = Kind::Named as u8;
    let b = Kind::Plain as u8;
    (a, b)
}
