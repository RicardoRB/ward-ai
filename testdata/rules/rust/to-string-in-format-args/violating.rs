fn show(count: u32, name: &str) {
    println!("{}", count.to_string());
    let line = format!("{} {}", name, count.to_string());
    let _ = line;
}
