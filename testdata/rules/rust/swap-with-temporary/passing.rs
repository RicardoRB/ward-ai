use std::mem;

fn exchange(items: &mut Vec<u32>, other: &mut Vec<u32>) {
    mem::swap(items, other);
    mem::swap(&mut items[0], &mut other[0]);
    let text = "mem::swap(items, &mut Vec::new())";
    // mem::swap(items, &mut Vec::new())
    let _ = text;
}
