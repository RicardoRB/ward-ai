#[inline]
pub fn first() {
    #![allow(unused_variables)]
}

#[allow(dead_code)]
pub fn second() {
    #![inline]
}

pub mod third {
    #![allow(dead_code)]
}
