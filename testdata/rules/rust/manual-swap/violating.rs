pub fn flip(mut a: u32, mut b: u32) -> (u32, u32) {
    let held = a;
    a = b;
    b = held;
    (a, b)
}

pub fn flip_items(items: &mut [u32]) {
    let held = items[0];
    items[0] = items[1];
    items[1] = held;
}
