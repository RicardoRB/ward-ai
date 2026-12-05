pub(in crate) fn first() {}
pub fn second() {}
fn third() {}

pub struct Holder {
    pub(crate) field: u8,
}

impl Holder {
    pub(crate) fn run(&self) -> u8 {
        self.field
    }
}
