pub fn show(value: u32) {
    match value {
        v => println!("{v}"),
    }
}

pub fn ignore(value: u32) -> u32 {
    match value {
        _ => {
            1
        }
    }
}
