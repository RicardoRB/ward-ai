pub(crate) fn a() {}
pub(self) fn b() {}
pub(in crate::outer) fn c() {}

// pub(in crate) fn d() {}
pub const TEXT: &str = "pub(in crate) fn e() {}";
