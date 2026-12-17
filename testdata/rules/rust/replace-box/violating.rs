fn reset(slot: &mut Box<Node>, holder: &mut Holder) {
    *slot = Box::new(Node::new());
    holder.node = Box::new(Node::empty());
}
