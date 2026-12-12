struct Bag {
    items: Vec<u8>,
}
struct Pile {
    items: Vec<u8>,
}

impl Bag {
    pub fn iter(&self) -> std::slice::Iter<'_, u8> {
        self.items.iter()
    }
}
impl<'a> IntoIterator for &'a Bag {
    type Item = &'a u8;
    type IntoIter = std::slice::Iter<'a, u8>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl Pile {
    fn iter(&self) -> std::slice::Iter<'_, u8> {
        self.items.iter()
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
}

// pub fn iter(&self) in a comment
const NOTE: &str = "pub fn iter(&self)";
