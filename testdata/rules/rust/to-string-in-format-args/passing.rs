fn show(count: u32, name: &str) {
    println!("{}", count);
    let a = format!("{}", count.to_string().len());
    let b = count.to_string();
    let c = format!("{b}");
    let text = "println!(\"{}\", count.to_string())";
    // println!("{}", count.to_string());
    let _ = (a, c, text, name);
}
