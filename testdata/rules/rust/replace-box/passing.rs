fn reset(slot: &mut Box<Node>, holder: &mut Holder) {
    **slot = Node::new();
    holder.node = other_box();
    let fresh = Box::new(Node::new());
    holder.node = fresh;
}

// slot = Box::new(Node::new()); in a comment
const NOTE: &str = "slot = Box::new(Node::new());";
