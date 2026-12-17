use std::mem::{size_of, size_of_val};

fn bytes(values: &[u32]) -> (usize, usize) {
    let a = size_of_val(values);
    let b = values.len() * 2;
    let c = size_of::<u32>() * 4;
    let text = "values.len() * size_of::<u32>()";
    // values.len() * size_of::<u32>()
    let _ = (c, text);
    (a, b)
}
