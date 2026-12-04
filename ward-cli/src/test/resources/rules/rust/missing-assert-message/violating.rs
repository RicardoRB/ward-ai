pub fn a(x: bool) {
    assert!(x);
}

pub fn b(x: u32) {
    assert_eq!(x, 1);
}

pub fn c(x: u32) {
    assert_ne!(x, 1);
}

pub fn d(x: bool) {
    debug_assert!(x);
}

pub fn e(x: u32) {
    debug_assert_eq!(x, 1);
}

pub fn f(x: bool) {
    assert!(x,);
}
