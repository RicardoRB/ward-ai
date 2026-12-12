pub struct Table;

impl Table {
    pub fn handler() {}
}

pub enum Kind {
    Plain,
}

pub fn address() -> (fn(), u8, u32) {
    let _ = (u32::max as u8, f64::max as u8);
    let text = "Table::handler as usize";
    // Table::handler as usize
    let _ = text;
    (Table::handler as fn(), Kind::Plain as u8, u32::MAX as u32)
}
