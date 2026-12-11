fn bind(value: String) -> usize {
    let ref text = value;
    text.len()
}

fn arg(ref value: String) -> usize {
    value.len()
}
