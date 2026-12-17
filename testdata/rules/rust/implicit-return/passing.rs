pub fn value(flag: bool) -> u32 {
    if flag {
        return 1;
    }
    return 7;
}

pub fn unit(flag: bool) {
    if flag {
        println!("on");
    }
}

pub fn closure() -> u32 {
    let text = "7";
    // 7
    let add = |a: u32| { a + 1 };
    return add(text.len() as u32);
}
