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

struct Listener;

impl Listener {
    fn poll_accept(&mut self, cx: &mut u32) -> u32 {
        *cx
    }
}

trait Accept {
    fn poll_accept(&mut self, cx: &mut u32) -> u32;
    fn local(&self, cx: u32) -> u32;
}

impl Accept for Listener {
    fn poll_accept(&mut self, cx: &mut u32) -> u32 {
        Self::poll_accept(self, cx)
    }

    fn local(&self, cx: u32) -> u32 {
        self.local(cx)
    }
}

struct Stream;

impl Stream {
    fn poll_recv(&mut self, cx: &mut u32) -> u32 {
        *cx
    }
}

trait Recv {
    fn poll_recv(&mut self, cx: &mut u32) -> u32;
}

impl Recv for Stream {
    fn poll_recv(&mut self, cx: &mut u32) -> u32 {
        self.poll_recv(cx)
    }
}

fn link(src: &str, dst: &str, n: u32) {
    use std::os::unix::fs::symlink;
    if n > 0 {
        symlink(src, dst).unwrap();
        link(src, dst, n - 1);
    }
}

fn link_again(src: &str, n: u32) {
    use std::fs::copy as link_again;
    if n > 0 {
        link_again(src, src).unwrap();
    }
}

fn outer(flag: bool, n: u32) -> u32 {
    fn outer(flag: bool, n: u32) -> u32 {
        if n == 0 || flag { 0 } else { outer(flag, n - 1) + 1 }
    }
    outer(flag, n)
}

fn bound(marker: u32, n: u32) -> u32 {
    let bound = |a: u32, b: u32| a + b;
    bound(marker, n)
}
