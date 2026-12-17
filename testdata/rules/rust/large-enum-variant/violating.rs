pub enum Message {
    Ping,
    Bulk([u8; 512]),
    Small(u8),
}
