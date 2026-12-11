pub trait Wait {
    fn id(&self) -> u32;
}

// The type is declared elsewhere, so `self.id()` may be one of its own methods.
impl Wait for StdChild {
    fn id(&self) -> u32 {
        self.id()
    }
}

pub struct Signal;

impl Signal {
    pub fn poll(&self) -> u32 {
        1
    }
}

pub trait Stream {
    fn poll(&self) -> u32;
}

// The inherent `poll` of the type is the one that the call reaches.
impl Stream for Signal {
    fn poll(&self) -> u32 {
        self.poll()
    }
}
