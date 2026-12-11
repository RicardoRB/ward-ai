struct Counter(u32);

impl Counter {
    fn read(self: &Self) -> u32 {
        self.0
    }
    fn bump(self: &mut Self) {
        self.0 += 1;
    }
    fn finish(self: Self) -> u32 {
        self.0
    }
}
