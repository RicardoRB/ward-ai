pub fn empty() -> String {
    String::new()
}

pub fn boxed() -> Box<str> {
    "".into()
}

pub fn shared() -> std::sync::Arc<str> {
    let name: std::sync::Arc<str> = "".into();
    name
}

pub fn in_vec() -> Vec<String> {
    vec![String::new()]
}

pub fn in_format() {
    println!("{}", String::new());
}

// "".to_string()
pub const WARD_1032_IN_A_STRING: &str = r##""".to_string()"##;
