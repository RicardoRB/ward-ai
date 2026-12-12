pub struct Table;

impl Table {
    pub fn handler() {}
}

pub enum Kind {
    Plain,
}

pub fn address() -> (usize, u64, u64, u8) {
    let _ = (u32::max as u64, f64::max as u64);
    let text = "Table::handler as u64";
    // Table::handler as u64
    let _ = text;
    (Table::handler as usize, u64::MAX as u64, 5 as u64, Kind::Plain as u8)
}
