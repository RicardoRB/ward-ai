pub struct Bag {
    items: Vec<u8>,
}

impl Bag {
    pub fn iter(&self) -> std::slice::Iter<'_, u8> {
        self.items.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut u8> {
        self.items.iter_mut()
    }

    pub fn items(&self) -> Vec<u8> {
        let text = "pub fn iter(&self) -> Vec<u8> {}";
        // pub fn iter(&self) -> Vec<u8> {}
        let _ = text;
        self.items.clone()
    }
}
