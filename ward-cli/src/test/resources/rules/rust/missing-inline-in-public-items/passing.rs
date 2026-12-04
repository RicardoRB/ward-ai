#[inline]
pub fn first() {}

#[inline(always)]
pub fn second() {}

#[inline(never)]
pub fn third() {}

fn fourth() {}

pub(crate) fn fifth() {}

pub struct Holder;

impl Holder {
    #[inline]
    pub fn sixth(&self) {}

    fn seventh(&self) {}
}

pub trait Source {
    fn eighth(&self);
}

#[no_mangle]
pub extern "C" fn ninth() {}
