fn even(a: u32, b: u32) -> bool {
    a % 2 == 0 || (a % b) != 0
}

const BATCH: u8 = 31;
const TASKS: usize = sized(50);

struct Worker {
    tick: u32,
    interval: u32,
}

impl Worker {
    fn due(&self, core: &Worker, items: &[u8], tick: Tick) -> bool {
        let first = self.tick % self.interval == 0;
        let second = core.tick % self.limit() == 0;
        let third = tick % BATCH == 0;
        let fourth = items.len() % 2 == 0;
        for i in 0..TASKS {
            record(i % 128 == 0);
        }
        let cast = (raw() as u64) % 8 != 0;
        first && second && third && fourth && cast
    }
}

fn typed_by_their_source(v: &[u32], s: &str, a: u64) {
    for (i, x) in v.iter().enumerate() {
        check(i % 2 == 0, x);
    }
    for x in v {
        check(x % 3 == 0, x);
    }
    let j = 1;
    check(v[j] % 2 == 0, j);
    check(s.chars().count() % 2 == 0, s);
    let larger = a.max(3);
    check(larger % 4 == 0, a);
}
