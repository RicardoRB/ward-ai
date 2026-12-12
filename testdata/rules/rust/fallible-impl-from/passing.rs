struct Port(u16);

impl From<u16> for Port {
    fn from(value: u16) -> Self {
        Port(value)
    }
}

impl TryFrom<u32> for Port {
    type Error = std::num::TryFromIntError;
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Ok(Port(value.try_into().unwrap()))
    }
}

impl Port {
    fn parse(text: &str) -> Port {
        Port(text.parse().unwrap())
    }
}

fn show() -> &'static str {
    // value.try_into().unwrap() in a From impl
    "value.try_into().unwrap()"
}
