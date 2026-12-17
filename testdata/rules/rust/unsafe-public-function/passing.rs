pub fn first(values: &[u32]) -> u32 {
    read(values, 0)
}

fn read(values: &[u32], index: usize) -> u32 {
    unsafe { *values.get_unchecked(index) }
}

pub fn safe(values: &[u32]) -> u32 {
    values[0]
}

pub(crate) fn last(values: &[u32]) -> u32 {
    let n = values.len() - 1;
    unsafe { *values.get_unchecked(n) }
}

// pub fn first(values: &[u32]) -> u32 {
pub const WARD_1032_IN_A_STRING: &str = r##"pub fn first(values: &[u32]) -> u32 {"##;

pub fn main() {
    unsafe { std::env::remove_var("TRACE") };
}
