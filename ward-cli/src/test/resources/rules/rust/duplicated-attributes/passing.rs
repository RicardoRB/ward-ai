#[allow(dead_code)]
#[warn(dead_code)]
pub fn first() {}

#[allow(dead_code, reason = "a")]
#[allow(unused, reason = "a")]
pub fn second() {}

#[inline]
#[inline(always)]
pub fn third() {}
