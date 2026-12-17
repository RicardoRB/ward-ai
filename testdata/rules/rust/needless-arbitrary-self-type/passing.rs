use std::rc::Rc;

struct Counter(u32);

impl Counter {
    fn read(&self) -> u32 {
        self.0
    }
    fn shared(self: Rc<Self>) -> u32 {
        self.0
    }
    fn boxed(self: Box<Self>) -> u32 {
        self.0
    }
    // fn read(self: &Self) -> u32 { self.0 }
    const TEXT: &'static str = "fn read(self: &Self) -> u32";
}
