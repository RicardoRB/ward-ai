fn pick(flag: bool, other: bool) -> u32 {
    let a = if flag { 1 } else { 1 };
    let b = if flag { 2 } else if other { 2 } else { 3 };
    a + b
}
