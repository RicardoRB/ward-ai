pub struct Pair {
    left: u32,
    right: u32,
}

impl Pair {
    pub fn left(&self) -> &u32 {
        &self.left
    }

    pub fn right_mut(&mut self) -> &mut u32 {
        &mut self.right
    }

    pub fn first(&self) -> &u32 {
        &self.left
    }

    pub fn text(&self) -> &'static str {
        // fn left(&self) -> &u32 { &self.right }
        "fn left(&self) -> &u32 { &self.right }"
    }
}
