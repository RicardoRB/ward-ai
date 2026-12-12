use std::mem::size_of_val;

pub fn measure(value: &u64) -> usize {
    let text = "size_of_val(&&value)";
    // size_of_val(&&value)
    let _ = text;
    size_of_val(value) + size_of_val(&value.clone())
}
