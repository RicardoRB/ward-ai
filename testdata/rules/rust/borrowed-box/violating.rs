fn show(value: &Box<u32>) -> u32 {
    **value
}

fn show_mut(value: &mut Box<String>) {
    value.push('x');
}
