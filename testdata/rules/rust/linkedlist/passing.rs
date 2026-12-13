use std::collections::VecDeque;

fn build() -> VecDeque<u32> {
    let mut list = VecDeque::new();
    list.push_back(1);
    list
}

struct LinkedListNode;

fn text() -> &'static str {
    "LinkedList<u32>"
}
// LinkedList<u32>

use std::collections::LinkedList;

trait Gather {
    type Out;
    fn gather(self) -> Self::Out;
}

impl<T> Gather for LinkedList<T> {
    type Out = LinkedList<T>;

    fn gather(self) -> LinkedList<T> {
        self
    }
}
