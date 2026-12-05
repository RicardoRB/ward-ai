use std::collections::HashMap;
use std::mem;

pub fn first() {
    let _ = HashMap::<u8, u8>::new();
    let mut a = 1;
    let mut b = 2;
    mem::swap(&mut a, &mut b);
    let _ = std::mem::size_of::<u8>;
    let _ = std::mem::drop;
}
