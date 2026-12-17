struct Plain {
    count: u32,
}

pub fn run(plain: Plain) {
    drop(plain);
    std::mem::drop(Plain { count: 1 });
}
