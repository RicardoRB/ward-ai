#[derive(Copy)]
pub struct Canonical {
    x: u32,
}

impl Clone for Canonical {
    fn clone(&self) -> Self {
        *self
    }
}

pub struct Owned {
    name: String,
}

impl Clone for Owned {
    fn clone(&self) -> Self {
        Owned { name: self.name.clone() }
    }
}

pub fn text() -> &'static str {
    // impl Clone for Point { Point { x: self.x } }
    "impl Clone for Point { Point { x: self.x } }"
}
