fn pick(flag: bool) -> u32 {
    if flag { 1 } else { 2 }
}

fn option(flag: bool) -> Option<u32> {
    flag.then_some(1)
}

fn text() -> &'static str {
    "flag.then_some(1).unwrap_or(2)"
}
// flag.then_some(1).unwrap_or(2)
