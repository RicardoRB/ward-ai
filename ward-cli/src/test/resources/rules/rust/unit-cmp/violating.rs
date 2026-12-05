fn first() {}

fn second() {}

pub fn same_result() -> bool {
    first() == second()
}

pub fn different_result() -> bool {
    first() != second()
}

pub fn with_a_unit_local() -> bool {
    let nothing = ();
    nothing == ()
}

pub struct Counter {
    pub count: u32,
}

impl Counter {
    fn reset(&mut self) {
        self.count = 0;
    }

    pub fn compares_methods(&mut self) -> bool {
        self.reset() == ()
    }
}
