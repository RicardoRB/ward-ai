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

fn counted(v: &[u32], words: &[&str]) {
    let mut sum = 0;
    for x in v {
        sum = sum + x;
    }
    let mut ratio = 0.0;
    ratio = ratio + half();
    let mut next = 1;
    next = next * step();
    let mut all = true;
    all = all & check();
    let mut total = Duration::from_secs(0);
    total = total + tick();
    let mut deadline = Instant::now();
    deadline = deadline + tick();
    let mut first = words[0].to_string();
    first = first + " ";
    let mut label = format!("x");
    label = label + tail();
}
