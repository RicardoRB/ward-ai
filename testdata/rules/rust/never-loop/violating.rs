pub fn first(items: &[u32]) -> u32 {
    let mut seen = 0;
    for item in items {
        seen = *item;
        break;
    }
    seen
}

pub fn once(mut ready: bool) -> u32 {
    let mut total = 0;
    while ready {
        total += 1;
        ready = false;
        break;
    }
    total
}

pub fn leave(items: &[u32]) -> u32 {
    loop {
        println!("{}", items.len());
        return 7;
    }
}
