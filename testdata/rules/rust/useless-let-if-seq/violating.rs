fn pick(flag: bool) -> u32 {
    let mut value = 1;
    if flag {
        value = 2;
    }
    value
}

fn choose(flag: bool) -> u32 {
    let mut value = 1;
    if flag {
        value = 2;
    } else {
        value = 3;
    }
    value
}
