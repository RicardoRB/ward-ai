fn head(values: &[u32], list: Vec<u32>) -> Option<&u32> {
    let a = values.first();
    let b = values[1..].iter().next();
    let c = values[..].iter().last();
    let d = list.iter().next();
    let text = "values[..].iter().next()";
    // values[..].iter().next()
    let _ = (b, c, d, text);
    a
}
