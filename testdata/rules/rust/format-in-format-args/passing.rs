fn show(name: &str, count: u32) -> String {
    println!("{name} {count}");
    let line = format!("row {}", count);
    let inner = format!("{count}");
    let note = "println!(\"{}\", format!(\"{}\", 1))";
    // println!("{}", format!("{}", 1));
    let _ = (inner, note);
    line
}
