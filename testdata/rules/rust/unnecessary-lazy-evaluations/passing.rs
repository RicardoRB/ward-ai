fn pick(value: Option<u32>) -> u32 {
    value.unwrap_or(3)
}

fn computed(value: Option<u32>) -> u32 {
    value.unwrap_or_else(|| compute())
}

fn compute() -> u32 {
    3
}

fn flag(on: bool) -> Option<u32> {
    on.then_some(1)
}

fn text() -> &'static str {
    "value.unwrap_or_else(|| 3)"
}
// value.unwrap_or_else(|| 3)
