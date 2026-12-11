pub fn show(o: Option<u32>) {
    match o {
        Some(v) => println!("{v}"),
        _ => {
            println!("none");
            println!("really");
        }
    }
}
