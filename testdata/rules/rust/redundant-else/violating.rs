pub fn check(value: u32) -> u32 {
    if value > 3 {
        return 1;
    } else {
        println!("small");
    }
    2
}

pub fn skip(items: &[u32]) {
    for item in items {
        if *item == 0 {
            println!("zero");
            continue;
        } else {
            println!("{item}");
        }
    }
}

pub fn chain(items: &[u32], limit: u32) -> u32 {
    let mut total = 0;
    for item in items {
        if *item == 0 {
            return total;
        } else if *item > limit {
            break;
        } else {
            total += item;
        }
    }
    total
}
