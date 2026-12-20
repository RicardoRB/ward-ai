struct Service(u8, Option<String>);

impl Service {
    fn m0(&self) -> u8 {
        self.0 + 0
    }
    fn m1(&self) -> u8 {
        self.0 + 1
    }
    fn m2(&self) -> u8 {
        self.0 + 0
    }
    fn m3(&self) -> u8 {
        self.0 + 1
    }
    fn m4(&self) -> u8 {
        self.0 + 0
    }
    fn m5(&self) -> u8 {
        self.0 + 1
    }
    fn m6(&self) -> u8 {
        self.0 + 0
    }
    fn m7(&self) -> u8 {
        self.0 + 1
    }
    fn m8(&self) -> u8 {
        self.0 + 0
    }
    fn m9(&self) -> u8 {
        self.0 + 1
    }
    fn m10(&self) -> u8 {
        self.0 + 0
    }
}

struct Generic<T>(T);

impl<T: Copy> Generic<T> {
    fn new(value: T) -> Self {
        Self(value)
    }
    fn m0(&self) -> u8 {
        1 + 0
    }
    fn m1(&self) -> u8 {
        1 + 1
    }
    fn m2(&self) -> u8 {
        1 + 0
    }
    fn m3(&self) -> u8 {
        1 + 1
    }
    fn m4(&self) -> u8 {
        1 + 0
    }
    fn m5(&self) -> u8 {
        1 + 1
    }
    fn m6(&self) -> u8 {
        1 + 0
    }
    fn m7(&self) -> u8 {
        1 + 1
    }
    fn m8(&self) -> u8 {
        1 + 0
    }
    fn m9(&self) -> u8 {
        1 + 1
    }
}

struct Doing(u8, Option<String>);

impl Doing {
    fn m0(&self) -> u8 {
        self.0 + 0
    }
    fn m1(&self) -> u8 {
        self.0 + 1
    }
    fn m2(&self) -> u8 {
        self.0 + 0
    }
    fn m3(&self) -> u8 {
        self.0 + 1
    }
    fn m4(&self) -> u8 {
        self.0 + 0
    }
    fn m5(&self) -> u8 {
        self.0 + 1
    }
    fn m6(&self) -> u8 {
        self.0 + 0
    }
    fn m7(&self) -> u8 {
        self.0 + 1
    }
    fn plus(&self) -> u8 {
        self.0 + 1
    }
    fn double(&mut self, v: u8) {
        self.0 = v * 2;
    }
    fn checked(&mut self, v: u8) {
        self.0 = v;
        self.0 += 1;
    }
    fn other(&mut self, v: u8) {
        self.0 = 5;
    }
}
