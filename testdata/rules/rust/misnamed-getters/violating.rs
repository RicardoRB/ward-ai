pub struct Pair {
    left: u32,
    right: u32,
}

impl Pair {
    pub fn left(&self) -> &u32 {
        &self.right
    }

    pub fn right_mut(&mut self) -> &mut u32 {
        &mut self.left
    }
}
