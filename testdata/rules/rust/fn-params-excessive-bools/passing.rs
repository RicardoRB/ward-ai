fn configure(a: bool, b: bool, c: bool) -> bool {
    a && b && c
}

fn mixed(name: &str, on: bool, count: u8, deep: bool, fast: bool) -> usize {
    let _ = (on, deep, fast);
    name.len() + usize::from(count)
}

pub fn exported(a: bool, b: bool, c: bool, d: bool) -> bool {
    a && b && c && d
}

struct Switches;

impl Switches {
    pub fn set(&self, a: bool, b: bool, c: bool, d: bool) -> bool {
        a || b || c || d
    }
}

impl PartialEq<(bool, bool, bool, bool)> for Switches {
    fn eq(&self, other: &(bool, bool, bool, bool)) -> bool {
        other.0
    }
}

fn text() -> &'static str {
    // fn f(a: bool, b: bool, c: bool, d: bool)
    "fn f(a: bool, b: bool, c: bool, d: bool)"
}
