fn cut(text: &str, path: &std::path::Path) {
    let a: Vec<&str> = text.split(',').collect();
    let b = text.split(", ");
    let c = text.replace(' ', "");
    let d = path.starts_with("a");
    let e = text.contains("a");
    let literal = "text.split(\",\")";
    // text.split(",")
    let _ = (a, b, c, d, e, literal);
}
