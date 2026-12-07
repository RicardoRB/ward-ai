pub fn empty() -> String {
    "".to_string()
}

pub fn owned() -> String {
    String::from("")
}

pub fn owned_str() -> String {
    "".to_owned()
}

pub fn in_vec() -> Vec<String> {
    vec![String::from("")]
}

pub fn in_format() {
    println!("{}", "".to_owned());
}

pub fn in_nested(items: Vec<String>) -> String {
    format!("{}", items.join(&format!("{}", "".to_string())))
}
