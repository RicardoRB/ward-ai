pub fn corners(values: &[u32]) -> u32 {
    values[0] + values[1] + values[2]
}

pub fn owned(values: Vec<u32>) -> u32 {
    values[0] + values[1] + values[2]
}

pub struct Row {
    cells: Vec<u32>,
}

impl Row {
    pub fn total(&self) -> u32 {
        self.cells[0] + self.cells[1] + self.cells[2]
    }
}

pub fn in_closure(rows: &[u32]) -> u32 {
    let sum = || rows[0] + rows[1] + rows[2];
    sum()
}

pub fn boxed(values: Box<[u32]>) -> u32 {
    values[0] + values[1] + values[2]
}

pub fn further_down(values: &mut Vec<u32>, flag: bool) -> u32 {
    values[0] = 7;
    if flag {
        return values[1] + values[2];
    }
    0
}
