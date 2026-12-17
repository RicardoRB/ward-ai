use std::convert::Infallible;
use std::str::FromStr;

struct Meters(u32);

impl TryFrom<i64> for Meters {
    type Error = String;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        u32::try_from(value).map(Meters).map_err(|e| e.to_string())
    }
}

impl From<u8> for Meters {
    fn from(value: u8) -> Self {
        Meters(u32::from(value))
    }
}

impl FromStr for Meters {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Meters(text.len() as u32))
    }
}

// impl TryFrom<u32> for Meters { type Error = Infallible; }
const NOTE: &str = "impl TryFrom<u32> for Meters { type Error = Infallible; }";
