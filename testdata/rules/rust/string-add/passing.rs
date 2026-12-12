fn greet(name: String, count: u32, suffix: &str) -> String {
    let mut hello = name;
    hello.push_str("!");
    let total = count + 1;
    let text = "name + \"!\"";
    // name + "!"
    let joined = format!("{hello}{suffix}");
    let _ = (total, text);
    joined
}
