fn read(value: &u32) -> u32 {
    *value
}

fn write(value: &mut u32) {
    *value += 1;
}

pub fn run() -> u32 {
    let mut n = 3;
    write(&mut n);
    read(&n)
}

pub fn outside(mut n: u32) -> u32 {
    elsewhere(&mut n)
}
