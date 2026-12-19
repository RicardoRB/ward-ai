pub fn negated(values: &[i32]) -> Vec<i32> {
    values.iter().flat_map(|value| value.checked_neg()).collect()
}

fn half(value: &u32) -> Option<u32> {
    value.checked_div(2)
}

pub fn halves(values: &[u32]) -> Vec<u32> {
    values.iter().flat_map(half).collect()
}
