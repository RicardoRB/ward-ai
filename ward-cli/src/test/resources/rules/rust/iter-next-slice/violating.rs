pub fn first_of_array(a: [u8; 4]) -> u8 {
    let first = a.iter().next();
    *first.unwrap()
}

pub fn first_of_vec(v: Vec<String>) -> Option<String> {
    v.iter().next().cloned()
}

pub fn first_of_local() -> Option<u8> {
    let items: Vec<u8> = Vec::new();
    items.iter().next().copied()
}

pub struct Holder {
    items: Vec<u32>,
}

impl Holder {
    pub fn head(&self) -> Option<&u32> {
        self.items.iter().next()
    }
}
