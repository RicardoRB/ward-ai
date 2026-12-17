fn next_even(value: Option<u32>) -> Option<u32> {
    let v = value?;
    if v % 2 == 0 { Some(v) } else { None }
}

fn lengths(values: Vec<Option<u32>>) -> Vec<u32> {
    values.into_iter().flatten().collect()
}

fn not_last(value: Option<u32>) -> usize {
    let again = value.and_then(|v| v.checked_add(1));
    again.map_or(0, |v| v as usize)
}

fn other_type(value: Vec<u32>) -> Vec<u32> {
    value.and_then(|v| v)
}

fn text() {
    let note = "value.and_then(|v| Some(v))";
    // value.and_then(|v| Some(v))
    let _ = note;
}
