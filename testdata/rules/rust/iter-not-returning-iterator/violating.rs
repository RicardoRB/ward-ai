pub struct Bag {
    items: Vec<u8>,
}

impl Bag {
    pub fn iter(&self) -> Vec<u8> {
        self.items.clone()
    }

    pub fn iter_mut(&mut self) {
        self.items.clear();
    }
}
