pub struct Table;

impl Table {
    pub fn handler() {}
}

pub fn address() -> (usize, u8) {
    (Table::handler as usize, Table::handler as u8)
}
