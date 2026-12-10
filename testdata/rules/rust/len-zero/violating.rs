pub fn empty(v: &[i32]) -> bool {
    v.len() == 0
}

pub fn local() -> bool {
    let v: Vec<i32> = vec![];
    v.len() == 0
}

pub struct Names {
    items: Vec<String>,
}

impl Names {
    pub fn some(&self) -> bool {
        self.items.len() > 0
    }
}

pub fn text(s: &str) -> bool {
    0 < s.len()
}
