pub fn show(value: Option<u32>) {
    match value {
        Some(v) => println!("{v}"),
        _ => (),
    }
}

pub fn block(value: Option<u32>) {
    match value {
        Some(v) => {
            println!("{v}");
            println!("again");
        }
        _ => {}
    }
}
