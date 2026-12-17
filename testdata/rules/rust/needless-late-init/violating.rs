pub fn size(big: bool) -> u32 {
    let n;
    if big {
        n = 10;
    } else {
        n = 1;
    }
    n
}

pub fn once() -> u32 {
    let n: u32;
    n = 4;
    n
}

pub fn nested(flag: bool) -> u32 {
    println!("start");
    if flag {
        let inner;
        inner = 7;
        return inner;
    }
    0
}
