pub struct Stack {
    items: Vec<u8>,
}

impl Stack {
    pub fn len(&self) -> usize {
        self.items.len()
    }
}
