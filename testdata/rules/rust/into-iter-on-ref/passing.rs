fn walk(values: &Vec<u32>, owned: Vec<u32>) {
    for value in values.iter() {
        let _ = value;
    }
    for value in owned.into_iter() {
        let _ = value;
    }
    let text = "(&values).into_iter()";
    // (&values).into_iter()
    let _ = text;
}
