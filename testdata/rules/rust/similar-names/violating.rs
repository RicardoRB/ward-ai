fn totals(checked_exp: u32, other: u32) -> u32 {
    let checked_eap = other + 1;
    let orange = 1;
    let ornange = 2;
    let source_a1 = 5;
    let source_b1 = 6;
    let value = match other {
        0 => 1,
        count => {
            let cnt = count;
            cnt
        }
    };
    checked_exp + checked_eap + orange + ornange + value + source_a1 + source_b1
}
