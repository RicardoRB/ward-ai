struct Port(u16);

impl From<u32> for Port {
    fn from(value: u32) -> Self {
        Port(value.try_into().unwrap())
    }
}

impl From<&str> for Port {
    fn from(value: &str) -> Self {
        if value.is_empty() {
            panic!("empty port");
        }
        Port(value.parse().expect("a port"))
    }
}
