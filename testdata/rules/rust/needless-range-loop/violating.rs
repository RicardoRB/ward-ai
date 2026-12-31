pub fn total(v: &[u32]) -> u32 {
    let mut sum = 0;
    for i in 0..v.len() {
        sum += v[i];
    }
    sum
}

fn remove(entries: &mut Vec<u32>, wanted: u32, other: &[u32]) {
    for i in 0..entries.len() {
        if entries[i] == wanted && other[i + 1] == wanted {
            entries.swap_remove(i);
            return;
        }
    }
}
