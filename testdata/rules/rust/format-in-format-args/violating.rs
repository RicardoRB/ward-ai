fn show(name: &str, count: u32) -> String {
    println!("{}", format!("{name} {count}"));
    let line = format!("row {}", format!("{count}"));
    line
}
