pub trait Reader {
    fn read(&self, count: u8) -> i32;
}
