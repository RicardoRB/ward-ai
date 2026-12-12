pub fn pick<'a>(left: &'a str, right: &'a str) -> &'a str {
    if left.len() > right.len() { left } else { right }
}

pub fn anonymous(value: &str) -> usize {
    value.len()
}

impl<'a> Wrapper<'a> {
    pub fn get(&self) -> &'a str {
        self.0
    }
}

pub fn count<'g>(graphs: impl Iterator<Item = &'g Graph>) -> usize {
    graphs.count()
}

// fn x<'z>(v: &'z str) {}
pub const TEXT: &str = "fn x<'z>(v: &'z str) {}";
