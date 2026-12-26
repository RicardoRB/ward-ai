trait Greet {
    fn name(&self) -> String;

    fn hello(&self) -> String {
        self.name()
    }

    fn bye(&self) {}
}

struct Guest;

impl Greet for Guest {
    fn name(&self) -> String {
        String::new()
    }
}
