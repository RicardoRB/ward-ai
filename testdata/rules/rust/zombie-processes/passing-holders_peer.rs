use std::process::Child;

pub struct Reaping {
    pub child: Child,
}

impl Drop for Reaping {
    fn drop(&mut self) {
        let _ = self.child.wait();
    }
}
