pub fn leak(v: Vec<i32>) {
    drop(v)
}

pub fn keep_in_macro(v: Vec<i32>) {
    assert_eq!(1, drop(v));
}

#[cfg(test)]
mod tests {
    fn in_test_module(v: Vec<i32>) {
        std::mem::forget(v)
    }
}

#[test]
fn test_function() {
    std::mem::forget(vec![1]);
}
