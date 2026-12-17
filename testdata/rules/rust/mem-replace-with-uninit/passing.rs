use std::mem;

fn swap_out(slot: &mut u32, other: &mut String) -> u32 {
    let old = mem::replace(slot, 0);
    let _ = mem::replace(other, String::new());
    let taken = mem::take(other);
    let text = "mem::replace(slot, mem::zeroed())";
    // mem::replace(slot, mem::zeroed())
    old + taken.len() as u32 + text.len() as u32
}
