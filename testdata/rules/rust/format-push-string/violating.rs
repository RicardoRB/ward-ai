fn build(out: &mut String, name: &str) {
    out.push_str(&format!("hello {name}"));
    *out += &format!("bye {name}");
}
