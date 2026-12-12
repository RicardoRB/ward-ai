fn combine(values: &[u32], flags: &[bool]) -> (bool, bool, u32, u32) {
    let all = flags.iter().fold(true, |acc, flag| acc && *flag);
    let any = flags.iter().fold(false, |acc, flag| acc || *flag);
    let sum = values.iter().fold(0, |total, value| total + value);
    let product = values.iter().fold(1, |total, value| total * value);
    (all, any, sum, product)
}
