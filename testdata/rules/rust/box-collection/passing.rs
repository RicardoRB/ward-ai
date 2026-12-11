struct Holder {
    items: Vec<u32>,
    name: String,
    node: Box<Node>,
    nested: Vec<Box<Node>>,
}

struct Node;

fn text() -> &'static str {
    "Box<Vec<u32>>"
}
// Box<Vec<u32>>
