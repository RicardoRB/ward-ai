pub struct Stack {
    items: Vec<u8>,
}

impl Stack {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

pub struct Queue {
    items: Vec<u8>,
}

impl Queue {
    fn len(&self) -> usize {
        self.items.len()
    }

    pub fn len_with(&self, extra: usize) -> usize {
        self.items.len() + extra
    }
}

fn text() -> &'static str {
    "pub fn len(&self) -> usize"
}
// pub fn len(&self) -> usize
