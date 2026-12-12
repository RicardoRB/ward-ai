pub struct Table;

impl Table {
    pub fn handler() {}
}

pub enum Kind {
    Plain,
}

pub fn address() -> (usize, u32, u8) {
    let _ = (u32::max as u32, f64::max as u32);
    let text = "Table::handler as u32";
    // Table::handler as u32
    let _ = text;
    (Table::handler as usize, u32::MAX as u32, Kind::Plain as u8)
}
