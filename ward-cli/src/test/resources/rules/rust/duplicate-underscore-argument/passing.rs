pub fn first(_a: u32, a: u32) -> u32 {
    a
}

pub fn second(a: u32, _b: u32) -> u32 {
    a
}

pub fn outer() {
    fn drop_it(ptr: u32) -> u32 {
        ptr
    }
    fn skip_it(_ptr: u32) {}
    skip_it(drop_it(1));
}
