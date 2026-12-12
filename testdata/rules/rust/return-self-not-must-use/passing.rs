struct Builder {
    size: u32,
}
impl Builder {
    #[must_use]
    fn with_size(self, size: u32) -> Self {
        Builder { size }
    }
    fn build() -> Self {
        Builder { size: 0 }
    }
    fn size(&self) -> u32 {
        self.size
    }
}
trait Make {
    fn make(self) -> Self;
}
impl Make for Builder {
    fn make(self) -> Self {
        self
    }
}
