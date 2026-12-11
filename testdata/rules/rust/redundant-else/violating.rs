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
