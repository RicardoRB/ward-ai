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
