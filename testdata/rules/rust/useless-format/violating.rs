pub fn name() -> String {
    format!("ward")
}

pub fn bound() -> String {
    let s = format!("text");
    s
}

pub fn escaped() -> String {
    let braces = format!("{{}}");
    braces
}

pub fn raw() -> String {
    let r = format!(r"text");
    r
}
