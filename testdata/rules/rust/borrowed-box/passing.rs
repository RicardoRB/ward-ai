fn show(value: &u32) -> u32 {
    *value
}

fn replace(value: &mut Box<String>) {
    *value = Box::new(String::new());
}

fn boxed(value: Box<u32>) -> u32 {
    *value
}

fn dynamic(value: &Box<dyn std::fmt::Debug>) -> String {
    format!("{value:?}")
}

fn text() -> &'static str {
    "&Box<u32>"
}
// &Box<u32>
