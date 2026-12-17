pub fn spin(mut counter: u32) -> u32 {
    let text = "loop { counter += 1; }";
    // loop { counter += 1; }
    let _ = text;
    loop {
        counter = counter.wrapping_add(1);
        if counter > 10 {
            break;
        }
    }
    loop {
        counter += 1;
        if counter > 20 {
            return counter;
        }
    }
}

pub fn serve() -> ! {
    loop {
        std::thread::yield_now();
    }
}
