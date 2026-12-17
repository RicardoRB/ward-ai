pub enum Even {
    First([u8; 100]),
    Second([u8; 120]),
}

pub enum Boxed {
    Ping,
    Bulk(Box<[u8; 512]>),
}

pub enum Generic<T> {
    Value(T),
    Bulk([u8; 512]),
}

pub enum One {
    Bulk([u8; 512]),
}

pub enum Empty {}
