pub fn flip(mut a: i32, mut b: i32) -> (i32, i32) {
    a = b;
    b = a;
    (a, b)
}

pub struct Pair {
    left: u8,
    right: u8,
}

impl Pair {
    pub fn flip(&mut self) {
        self.left = self.right;
        self.right = self.left;
    }
}

pub fn nested(flag: bool, mut a: i32, mut b: i32) -> i32 {
    if flag {
        a = b;
        b = a;
    }
    a + b
}
