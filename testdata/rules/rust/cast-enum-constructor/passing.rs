enum Kind {
    Plain,
    Named(u8),
}

pub fn codes() -> (u8, u8) {
    let a = Kind::Plain as u8;
    let b = Kind::Named(3);
    let c = Other::Named as u8;
    (a, c + if let Kind::Named(n) = b { n } else { 0 })
}
