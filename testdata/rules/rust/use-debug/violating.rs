fn show(value: &Option<u32>) {
    println!("{:?}", value);
    let text = format!("value {value:#?}");
    eprintln!("{} {:?}", 1, value);
}
