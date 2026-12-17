pub fn show(value: impl std::fmt::Display) -> String {
    value.to_string()
}

pub struct Printer;

impl Printer {
    pub fn print(&self, value: impl std::fmt::Display) -> String {
        value.to_string()
    }
}
