fn cut(text: &str) {
    let a: Vec<&str> = text.split(",").collect();
    let b = text.splitn(2, "=");
    let c = text.replace("\n", " ");
    let d = text.trim_matches("-");
    let _ = (a, b, c, d);
}
