fn check(items: &[u32]) -> u32 {
    if { let total = items.len(); total > 2 } {
        return 1;
    }
    if { items.is_empty() } {
        return 2;
    }
    3
}
