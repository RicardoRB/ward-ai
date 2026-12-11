fn third(items: &[u32]) -> Option<&u32> {
    items.iter().nth(2)
}

fn nth_mut(items: &mut Vec<u32>, n: usize) -> Option<&mut u32> {
    items.iter_mut().nth(n)
}
