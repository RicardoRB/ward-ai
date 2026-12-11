fn take(x: &mut &mut u32) {
    **x += 1;
}

fn make(value: &mut u32) {
    let twice = &mut &mut *value;
    **twice += 2;
}
