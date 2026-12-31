pub struct Bag {
    items: Vec<u8>,
}

impl<'a> IntoIterator for &'a Bag {
    type Item = &'a u8;
    type IntoIter = std::slice::Iter<'a, u8>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

struct Set;
pub struct NameSet(Vec<u8>);

impl<'a> IntoIterator for &'a NameSet {
    type Item = &'a u8;
    type IntoIter = std::slice::Iter<'a, u8>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

pub mod shelves {
    pub struct Shelf(Vec<u8>);

    impl<'a> IntoIterator for &'a Shelf {
        type Item = &'a u8;
        type IntoIter = std::slice::Iter<'a, u8>;

        fn into_iter(self) -> Self::IntoIter {
            self.0.iter()
        }
    }
}
