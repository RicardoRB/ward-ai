fn show(name: &str, count: u32) {
    println!("{} has {}", name, count);
    let line = format!("{:?}", count);
    let _ = line;
}
