fn pick(flag: bool) -> u32 {
    flag.then_some(1).unwrap_or(2) + flag.then(|| 1).unwrap_or_else(|| 2) + flag.then_some(3).unwrap_or_default()
}
