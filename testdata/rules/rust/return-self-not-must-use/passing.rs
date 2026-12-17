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

#[must_use = "apply the options to use them"]
pub struct Options {
    size: u32,
}
impl Options {
    pub fn set_size(mut self, size: u32) -> Self {
        self.size = size;
        self
    }
}

pub struct Inner {
    size: u32,
}
impl Inner {
    pub(crate) fn grown(&self) -> Self {
        Inner { size: self.size + 1 }
    }
}

pub struct Channel {
    shared: std::sync::Arc<Vec<u32>>,
}
impl Channel {
    pub fn subscribe(&self) -> Self {
        Channel { shared: self.shared.clone() }
    }
    pub fn resubscribe(&self) -> Self {
        Self::attach(std::sync::Arc::clone(&self.shared))
    }
    fn attach(shared: std::sync::Arc<Vec<u32>>) -> Self {
        Channel { shared }
    }
}
