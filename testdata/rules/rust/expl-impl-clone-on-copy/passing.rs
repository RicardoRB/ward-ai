#[derive(Clone, Copy)]
pub struct Derived {
    x: u32,
}

pub struct Owned {
    name: String,
}

impl Clone for Owned {
    fn clone(&self) -> Self {
        Owned { name: self.name.clone() }
    }
}

#[derive(Copy)]
pub struct Wrapper<T>(T);

impl<T: Copy> Clone for Wrapper<T> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn text() -> &'static str {
    // #[derive(Copy)] impl Clone for Point
    "#[derive(Copy)] impl Clone for Point"
}
