struct Bag {
    items: Vec<u8>,
}

impl Bag {
    pub fn iter(&self) -> std::slice::Iter<'_, u8> {
        self.items.iter()
    }
}
