pub fn joined() -> String {
    let separator = MAIN_SEPARATOR_STR;
    separator.to_owned()
}

pub fn owned() -> String {
    MAIN_SEPARATOR.to_string()
}

// &MAIN_SEPARATOR.to_string()
pub const TEXT: &str = "&MAIN_SEPARATOR.to_string()";
