pub fn decode(raw: u8) -> Option<Mode> {
    (raw < 2).then_some(unsafe { std::mem::transmute::<u8, Mode>(raw) })
}

#[repr(u8)]
pub enum Mode {
    Off,
    On,
}
