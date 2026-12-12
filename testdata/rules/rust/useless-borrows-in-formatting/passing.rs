fn show(name: String, count: u32) {
    println!("{} {}", name, count);
    let mut sink = String::new();
    let _ = std::fmt::Write::write_fmt(&mut sink, format_args!("{}", count));
    let note = "println!(\"{}\", &name)";
    // println!("{}", &name);
    let _ = note;
}
fn slice(text: &str, count: usize) -> String {
    format!("{}{}", &text[..count], &text[count..])
}
