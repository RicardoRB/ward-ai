fn take_all(mut items: Vec<u32>, mut name: String) -> (Vec<u32>, String) {
    let first: Vec<u32> = items.drain(..).collect();
    let second = name.drain(..).collect::<String>();
    (first, second)
}
