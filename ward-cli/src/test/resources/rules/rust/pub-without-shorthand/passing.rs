pub(crate) fn first() {}
pub fn second() {}
fn third() {}
pub(in crate::first) fn fourth() {}

pub struct Holder {
    pub(in crate) field: u8,
}

impl Holder {
    pub(in crate) fn run(&self) -> u8 {
        self.field
    }
}
