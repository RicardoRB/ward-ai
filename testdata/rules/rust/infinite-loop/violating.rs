pub fn spin(mut counter: u32) {
    loop {
        counter = counter.wrapping_add(1);
    }
}
