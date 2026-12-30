pub fn wrap(index: i32, len: i32) -> i32 {
    index % len
}

pub fn wrap_in_place(index: &mut i32, len: i32) {
    *index %= len;
}

pub fn odd(a: i32) -> bool {
    a % 2 == 1
}

pub fn positive(a: i32) -> bool {
    a % 2 > 0
}
