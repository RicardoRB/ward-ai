pub fn first<'a>(items: &'a [u32]) -> &'a u32 {
    &items[0]
}

pub struct Holder {
    name: String,
}

impl Holder {
    pub fn name<'a>(&'a self) -> &'a str {
        &self.name
    }
}
