fn countdown(unused: u32, n: u32) -> u32 {
    if n == 0 { 0 } else { countdown(unused, n - 1) }
}

struct Walker;

impl Walker {
    fn walk(&self, label: &str, depth: u32) {
        if depth > 0 {
            self.walk(label, depth - 1);
        }
    }

    fn collect(&self, seen: u32, depth: u32) {
        if depth > 0 {
            Self::collect(self, seen, depth - 1);
        }
    }

    fn make(flag: bool, n: u32) -> u32 {
        if n == 0 { 0 } else { Self::make(flag, n - 1) }
    }
}

trait Visit {
    fn visit(&self, depth: u32, label: &str) {
        if depth > 0 {
            self.visit(depth - 1, label);
        }
    }
}

struct Node;

impl Visit for Node {
    fn visit(&self, depth: u32, label: &str) {
        if depth > 0 {
            Visit::visit(self, depth - 1, label);
        }
    }
}

struct Leaf;

impl Visit for Leaf {
    fn visit(&self, depth: u32, label: &str) {
        if depth > 0 {
            <Self as Visit>::visit(self, depth - 1, label);
        }
    }
}
