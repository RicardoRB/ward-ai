pub fn swap(mut a: i32, mut b: i32) -> (i32, i32) {
    a = b;
    b = a;
    (a, b)
}

pub struct P {
    x: i32,
    y: i32,
}

impl P {
    pub fn flip(&mut self) {
        self.x = self.y;
        self.y = self.x;
    }
}

pub fn tail(mut a: i32, mut b: i32) {
    a = b;
    b = a
}
