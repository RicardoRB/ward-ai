use serde::Deserialize;

#[derive(Deserialize)]
pub struct Buffer {
    len: usize,
}

impl Buffer {
    pub fn first(&self, data: &[u8]) -> u8 {
        unsafe { *data.get_unchecked(self.len) }
    }
}
