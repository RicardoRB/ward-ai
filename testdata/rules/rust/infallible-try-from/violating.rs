use std::convert::Infallible;

struct Meters(u32);

impl TryFrom<u32> for Meters {
    type Error = Infallible;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Ok(Meters(value))
    }
}

struct Feet(u32);

impl std::convert::TryFrom<u8> for Feet {
    type Error = std::convert::Infallible;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Ok(Feet(u32::from(value)))
    }
}
