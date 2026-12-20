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
    fn get(&self) -> u8 { self.0 }
    fn get_ref(&self) -> &u8 { &self.0 }
    fn get_mut(&mut self) -> &mut u8 { &mut self.0 }
    fn name(&self) -> Option<&String> { self.label.as_ref() }
    fn text(&self) -> Option<&str> { self.label.as_deref() }
    fn set(&mut self, v: u8) { self.0 = v; }
    fn set_label(&mut self, v: Option<String>) { self.label = v; }
    fn with_value(mut self, v: u8) -> Self { self.0 = v; self }
    fn value(&mut self, v: u8) -> &mut Self { self.0 = v; self }
    fn first(&self) -> u8 { self.0 }
}

trait Contract {
    fn c0(&self);
    fn c1(&self);
    fn c2(&self);
    fn c3(&self);
    fn c4(&self);
    fn c5(&self);
    fn c6(&self);
    fn c7(&self);
    fn c8(&self);
    fn c9(&self);
    fn c10(&self);
    fn c11(&self);
    fn c12(&self);
    fn c13(&self);
    fn c14(&self);
}

impl Contract for Service {
    fn c0(&self) {}
    fn c1(&self) {}
    fn c2(&self) {}
    fn c3(&self) {}
    fn c4(&self) {}
    fn c5(&self) {}
    fn c6(&self) {}
    fn c7(&self) {}
    fn c8(&self) {}
    fn c9(&self) {}
    fn c10(&self) {}
    fn c11(&self) {}
    fn c12(&self) {}
    fn c13(&self) {}
    fn c14(&self) {}
}

struct Mixed(u8);

impl Mixed {
    const LIMIT: u8 = 3;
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
    fn outer(&self) -> u8 {
        fn helper() -> u8 {
            1
        }
        fn other() -> u8 {
            2
        }
        helper() + other()
    }
}

struct Split(u8);

impl Split {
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
}

impl Split {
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
    fn m11(&self) -> u8 {
        self.0 + 1
    }
}

macro_rules! many {
    () => {};
}

struct Generated(u8);

impl Generated {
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
    many!();
    many!();
}
