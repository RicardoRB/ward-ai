struct Bag {
    items: Vec<u8>,
}
struct Pile {
    items: Vec<u8>,
}

impl Bag {
    fn iter(&self) -> std::slice::Iter<'_, u8> {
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
impl IntoIterator for Pile {
    type Item = u8;
    type IntoIter = std::vec::IntoIter<u8>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

// impl IntoIterator for &Pile in a comment
const NOTE: &str = "impl IntoIterator for &Pile";

struct Hidden(Vec<u8>);

impl<'a> IntoIterator for &'a Hidden {
    type Item = &'a u8;
    type IntoIter = std::slice::Iter<'a, u8>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
