fn show(name: String, count: u32) {
    println!("{} {}", &name, count);
    let line = format!("{}", &count);
    let _ = line;
}
