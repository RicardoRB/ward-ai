pub fn in_bounds() -> i32 {
    let a = [1, 2, 3];
    a[2]
}

pub fn ends() -> usize {
    let e = [1, 2, 3];
    e[1..3].len() + e[3..].len() + e[..=2].len() + e[..].len()
}

pub fn a_vec_is_not_an_array() -> i32 {
    let v = vec![1, 2, 3];
    v[5]
}

pub fn a_slice_has_no_known_length(s: &[u8]) -> u8 {
    s[10]
}

pub fn shadowed() -> u8 {
    let a = [1, 2, 3];
    let a = [0u8; 9];
    a[8]
}

pub fn variable_index(i: usize) -> i32 {
    let a = [1, 2];
    a[i]
}

pub fn constant_length<const N: usize>(a: [u8; N]) -> u8 {
    a[10]
}

pub fn converted() -> i32 {
    let a = [1, 2, 3].to_vec();
    a[5]
}

pub fn other_function_other_array() -> u8 {
    let a = [0u8; 100];
    a[50]
}
