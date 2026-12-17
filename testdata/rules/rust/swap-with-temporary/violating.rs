use std::mem;

fn exchange(items: &mut Vec<u32>, other: &mut Vec<u32>) {
    mem::swap(items, &mut Vec::new());
    std::mem::swap(&mut Vec::new(), items);
    mem::swap(items, &mut other.clone());
}
