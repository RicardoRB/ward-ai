fn mix(a: u32, count: u32) -> u32 {
    let b = a + count;
    let total = [1, 2].iter().map(|c| c + b).sum::<u32>();
    total
}

trait Shift {
    fn shift(&self, amount: u32);
}

impl Shift for u32 {
    fn shift(&self, d: u32) {}
}

impl Other for u32 {
    fn other(&self, q: u32) {}
}

trait Scale {
    fn scale(&self, k: u32, other: u32);
}

impl Scale for u32 {
    fn scale(&self, k: u32, other: u32) {}
}

trait Area {
    fn area(&self, q: u32) -> u32;
}

impl other::Area for Square {
    fn area(&self, q: u32) -> u32 {
        q
    }
}

impl Area for Circle {
    fn area(&self, q: u32) -> u32 {
        let d = q;
        d
    }
}
