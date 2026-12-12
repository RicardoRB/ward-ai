pub struct Table;

impl Table {
    pub fn handler() {}
}

pub fn address() -> u64 {
    Table::handler as u64
}
