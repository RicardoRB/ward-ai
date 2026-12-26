trait Greet {
    fn name(&self) -> String;

    fn hello(&self) -> String {
        self.name()
    }

    #[deprecated]
    fn old(&self) {}

    #[doc(hidden)]
    fn internal(&self) {}
}

trait Plain {
    fn run(&self);
}

struct Guest;

impl Greet for Guest {
    fn name(&self) -> String {
        String::new()
    }

    fn hello(&self) -> String {
        String::new()
    }
}

impl Plain for Guest {
    fn run(&self) {}
}

impl Guest {
    fn own(&self) {}
}

impl Default for Guest {
    fn default() -> Self {
        Guest
    }
}

impl Drop for Guest {
    fn drop(&mut self) {}
}
