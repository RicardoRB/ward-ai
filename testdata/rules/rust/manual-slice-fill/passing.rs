pub fn clear(items: &mut [u32]) {
    items.fill(0);
}

pub fn number(items: &mut [u32]) {
    let mut next = 0;
    for item in items.iter_mut() {
        *item = next;
        next += 1;
    }
}

pub fn double(items: &mut [u32]) {
    for item in items.iter_mut() {
        *item = *item * 2;
    }
}

pub fn fresh(items: &mut [String]) {
    for item in items.iter_mut() {
        *item = String::from("x");
    }
}

// for item in items.iter_mut() { *item = 0; }
pub fn described() -> &'static str {
    "for item in items.iter_mut() { *item = 0; }"
}
