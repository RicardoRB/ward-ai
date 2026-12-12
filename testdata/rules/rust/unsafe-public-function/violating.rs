pub fn first(values: &[u32]) -> u32 {
    unsafe { *values.get_unchecked(0) }
}

pub const fn last(values: &[u32]) -> u32 {
    let n = values.len() - 1;
    unsafe { *values.get_unchecked(n) }
}

pub fn run(count: u32) {
    unsafe { std::env::set_var("COUNT", count.to_string()) };
}
