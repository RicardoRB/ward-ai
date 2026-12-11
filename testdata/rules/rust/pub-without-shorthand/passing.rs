pub(in crate) fn a() {}
pub(in crate::outer) fn b() {}
pub fn c() {}

// pub(crate) fn d() {}
pub const TEXT: &str = "pub(crate) fn e() {}";
