fn pick(flag: bool, other: bool) -> u32 {
    let a = if flag { 1 } else { 2 };
    let b = if flag { 2 } else if other { 3 } else { 4 };
    if flag {
    } else {
    }
    a + b
}

fn text() -> &'static str {
    "if flag { 1 } else { 1 }"
}
// if flag { 1 } else { 1 }
