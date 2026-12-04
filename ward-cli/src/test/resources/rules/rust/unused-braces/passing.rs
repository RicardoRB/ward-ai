pub fn run(flag: bool) -> i32 {
    if flag {
        return 1;
    }
    let _ = id({
        let inner = 2;
        inner + 1
    });
    3
}

fn id(value: i32) -> i32 {
    value
}
