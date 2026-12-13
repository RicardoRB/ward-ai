struct Builder {
    size: u32,
}
impl Builder {
    pub fn with_size(self, size: u32) -> Self {
        Builder { size }
    }
}
