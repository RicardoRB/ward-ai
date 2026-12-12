fn combine(values: &[u32]) -> u32 {
    let sum = values.iter().fold(0, |total, value| total + value * 2);
    let other = values.iter().fold(0, |total, value| value + total);
    let text = "values.iter().fold(0, |total, value| total + value)";
    // values.iter().fold(0, |total, value| total + value)
    let _ = text;
    sum + other
}
