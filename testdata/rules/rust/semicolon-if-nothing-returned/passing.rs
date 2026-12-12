fn run() {
    prepare();
    execute();
}

fn count(items: &[u8]) -> usize {
    items.len()
}

fn value(items: &[u8]) -> usize {
    compute(items)
}

fn field(point: &Point) {
    point.x
}

// fn run() { execute() } in a comment
const NOTE: &str = "fn run() { execute() }";
