pub fn width(value: Option<u32>) -> u32 {
    if let Some(inner) = value {
        inner + 1
    } else {
        0
    }
}

pub fn label(value: Option<&str>) -> String {
    if let Some(text) = value {
        text.to_uppercase()
    } else {
        String::from("none")
    }
}
