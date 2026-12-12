fn pick(value: Option<u32>) -> u32 {
    value.unwrap_or_else(|| 3)
}

fn named(value: Option<u32>) -> Result<u32, &'static str> {
    value.ok_or_else(|| "missing")
}

fn flag(on: bool) -> Option<u32> {
    on.then(|| 1)
}
