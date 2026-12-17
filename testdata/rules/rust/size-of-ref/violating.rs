use std::mem::size_of_val;

pub fn measure(value: &u64) -> usize {
    size_of_val(&&value)
}
