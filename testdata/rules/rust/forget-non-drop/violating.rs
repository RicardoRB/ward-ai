struct Plain {
    count: u32,
}

pub fn run(plain: Plain) {
    std::mem::forget(plain);
    core::mem::forget(Plain { count: 1 });
}
