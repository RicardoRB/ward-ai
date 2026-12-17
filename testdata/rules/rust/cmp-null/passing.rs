use std::ptr;

fn empty(p: *const u8) -> bool {
    p.is_null()
}

fn same(p: *const u8, q: *const u8) -> bool {
    p == q
}

fn make() -> *const u8 {
    ptr::null()
}

fn text() -> &'static str {
    "p == ptr::null()"
}
// p == ptr::null()
