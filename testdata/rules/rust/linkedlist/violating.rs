use std::collections::LinkedList;

fn build() -> LinkedList<u32> {
    let mut list = LinkedList::new();
    list.push_back(1);
    list
}

pub struct Holder;

impl Holder {
    pub fn items(&self) -> LinkedList<u32> {
        LinkedList::new()
    }
}
