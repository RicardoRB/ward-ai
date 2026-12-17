fn show(name: &str, count: u32) -> String {
    println!("{name} {count}");
    let line = format!("row {}", count);
    let inner = format!("{count}");
    let note = "println!(\"{}\", format!(\"{}\", 1))";
    // println!("{}", format!("{}", 1));
    let _ = (inner, note);
    line
}

fn aligned(label: &str) -> String {
    let padded = format!("{:<10}{}", format!("{label}:"), 1);
    let limited = format!("{:.3}", format!("{label}"));
    padded + &limited
}
