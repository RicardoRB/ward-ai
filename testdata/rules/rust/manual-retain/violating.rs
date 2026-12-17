fn keep_even(mut values: Vec<u32>) -> Vec<u32> {
    values = values.into_iter().filter(|v| v % 2 == 0).collect();
    values
}
