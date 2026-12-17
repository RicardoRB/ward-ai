fn configure(a: bool, b: bool, c: bool, d: bool) -> bool {
    a && b && c && d
}

fn mixed(name: &str, on: bool, loud: bool, count: u8, deep: bool, fast: bool) -> usize {
    let _ = (on, loud, deep, fast);
    name.len() + usize::from(count)
}

struct Switches;

impl Switches {
    fn set(&self, a: bool, b: bool, c: bool, d: bool, e: bool) -> bool {
        a || b || c || d || e
    }
}
