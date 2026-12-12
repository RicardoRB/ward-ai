pub struct Table;

impl Table {
    pub fn handler() {}
}

pub fn address() -> u32 {
    Table::handler as u32
}
