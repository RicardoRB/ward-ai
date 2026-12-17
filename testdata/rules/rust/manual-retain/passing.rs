fn keep_even(mut values: Vec<u32>, other: Vec<u32>) -> Vec<u32> {
    values.retain(|v| v % 2 == 0);
    values = other.into_iter().filter(|v| v % 2 == 0).collect();
    let kept: Vec<u32> = values.into_iter().filter(|v| v % 2 == 0).collect();
    let text = "values = values.into_iter().filter(|v| v % 2 == 0).collect();";
    // values = values.into_iter().filter(|v| v % 2 == 0).collect();
    let _ = text;
    kept
}
