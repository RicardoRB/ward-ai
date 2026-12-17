fn build() {
    let map = std::collections::HashMap::<u8, u8>::new();
    let order = std::cmp::Ordering::Less;
    let set: std::collections::HashSet<u8> = Default::default();
    let _ = (map, order, set);
}
