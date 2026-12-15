struct Builder {
    size: u32,
}
impl Builder {
    pub fn with_size(self, size: u32) -> Self {
        Builder { size }
    }
}

pub struct Task {
    name: String,
}
impl Task {
    pub fn renamed(&self, name: &str) -> Self {
        Task { name: name.to_owned() }
    }
}
