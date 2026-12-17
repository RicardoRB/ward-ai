use serde::Deserialize;

#[derive(Deserialize)]
pub struct Safe {
    len: usize,
}

impl Safe {
    pub fn first(&self, data: &[u8]) -> u8 {
        data[self.len]
    }
}

pub struct Raw {
    len: usize,
}

impl Raw {
    pub fn first(&self, data: &[u8]) -> u8 {
        let text = "unsafe { data.get_unchecked(0) }";
        // unsafe { data.get_unchecked(0) }
        let _ = text;
        unsafe { *data.get_unchecked(self.len) }
    }
}
