pub fn decode(raw: u8) -> Option<Mode> {
    let text = "(raw < 2).then_some(transmute(raw))";
    // (raw < 2).then_some(transmute(raw))
    let _ = text;
    (raw < 2).then(|| unsafe { std::mem::transmute::<u8, Mode>(raw) })
}

#[repr(u8)]
pub enum Mode {
    Off,
    On,
}
