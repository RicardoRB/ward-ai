pub fn clear(items: &mut [u32]) {
    for item in items.iter_mut() {
        *item = 0;
    }
}

pub fn mark(flags: &mut Vec<bool>) {
    for flag in &mut flags {
        *flag = true;
    }
}
