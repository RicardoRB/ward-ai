struct Counter {
    total: u32,
}

fn bump(mut x: u32, counter: &mut Counter) -> u32 {
    x = x + 1;
    counter.total = counter.total * 2;
    x = x & 3;
    x
}

struct Hasher(u64);

impl Hasher {
    fn write(&mut self, byte: u8) {
        self.0 = self.0 ^ mix(byte);
    }
}

struct Total;

impl std::ops::AddAssign for Total {
    fn add_assign(&mut self, other: Total) {}
}

fn more(mut name: String, suffix: &str, mut total: Total, one: Total, mut count: Unknown) {
    name = name + suffix;
    total = total + one;
    count = count + 1;
}
