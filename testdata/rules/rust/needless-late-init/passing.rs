pub fn size(big: bool) -> u32 {
    let n = if big { 10 } else { 1 };
    n
}

pub fn partial(big: bool) -> u32 {
    let n;
    if big {
        n = 10;
    } else {
        return 0;
    }
    n
}

pub fn later(big: bool) -> u32 {
    let n;
    println!("{big}");
    n = 4;
    n
}

// let n; n = 4;
pub fn described() -> &'static str {
    "let n; n = 4;"
}
