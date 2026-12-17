pub fn first(o: Option<u32>) -> u32 {
    let v = match o {
        Some(v) => v,
        None => return 0,
    };
    v
}

pub fn second(items: &[Option<u32>]) -> u32 {
    let mut total = 0;
    for item in items {
        let v = match item {
            Some(v) => v,
            _ => continue,
        };
        total += v;
    }
    total
}
