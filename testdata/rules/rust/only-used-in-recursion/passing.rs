fn countdown(limit: u32, n: u32) -> u32 {
    if n == limit { 0 } else { countdown(limit, n + 1) }
}

fn swapped(a: u32, b: u32) -> u32 {
    if b == 0 { 0 } else { swapped(b, a) }
}

fn changed(total: u32, n: u32) -> u32 {
    if n == 0 { total } else { changed(total + n, n - 1) }
}

fn ignored(_skip: u32, n: u32) -> u32 {
    if n == 0 { 0 } else { ignored(_skip, n - 1) }
}

fn printed(label: &str, n: u32) {
    if n > 0 {
        println!("{label}");
        printed(label, n - 1);
    }
}

fn shadowed(a: u32, n: u32) -> u32 {
    let a = a + 1;
    if n == 0 { a } else { shadowed(a, n - 1) }
}

fn not_recursive(a: u32) -> u32 {
    other(a)
}

fn other(a: u32) -> u32 {
    a
}

struct Tree {
    depth: u32,
}

impl Tree {
    fn height(&self, depth: u32) -> u32 {
        if depth == 0 { self.depth } else { self.height(depth - 1) }
    }
}
