pub fn first() {}

pub fn second<T>(_t: T) {}

pub struct Holder;

impl Holder {
    pub fn third(&self) {}

    pub const fn fourth() {}
}

pub trait Source {
    fn fifth(&self);

    fn sixth(&self) {}
}

impl Source for Holder {
    fn fifth(&self) {}
}

pub mod nested {
    pub fn seventh() {}
}

pub async fn eighth() {}

pub unsafe fn ninth() {}
