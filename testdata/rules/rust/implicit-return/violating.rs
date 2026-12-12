pub fn value(flag: bool) -> u32 {
    if flag {
        return 1;
    }
    7
}

pub fn choice(flag: bool) -> u32 {
    if flag { 1 } else { 2 }
}
