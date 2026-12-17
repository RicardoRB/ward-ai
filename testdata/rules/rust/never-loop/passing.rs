pub fn search(items: &[u32]) -> Option<u32> {
    for item in items {
        if *item > 3 {
            return Some(*item);
        }
    }
    None
}

pub fn retry(mut tries: u32) -> u32 {
    loop {
        tries += 1;
        if tries < 3 {
            continue;
        }
        break;
    }
    tries
}

pub fn drain(mut items: Vec<u32>) {
    while let Some(item) = items.pop() {
        println!("{item}");
    }
}

pub fn conditional(items: &[u32]) -> u32 {
    let mut total = 0;
    for item in items {
        total += item;
        if total > 9 {
            break;
        }
    }
    total
}

// loop { break; }
pub fn described() -> &'static str {
    "loop { break; }"
}
