use crate::util::linked_list::LinkedList;

pub struct Queue {
    pub waiters: LinkedList<u32>,
}
