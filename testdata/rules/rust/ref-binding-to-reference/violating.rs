pub fn show(value: Option<&str>) -> usize {
    if let Some(ref text) = value {
        text.len()
    } else {
        0
    }
}

pub fn first(pair: (&str, i32)) -> usize {
    let (ref name, _) = pair;
    name.len()
}
