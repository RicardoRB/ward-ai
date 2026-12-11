pub fn show<T: std::fmt::Display>(value: T) -> String {
    value.to_string()
}

fn private(value: impl std::fmt::Display) -> String {
    value.to_string()
}

pub fn returns() -> impl std::fmt::Display {
    1
}

pub fn text() -> &'static str {
    "pub fn show(value: impl Display)"
}
// pub fn show(value: impl Display)
