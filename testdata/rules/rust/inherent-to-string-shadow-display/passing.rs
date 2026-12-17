use std::fmt;

struct Money(u32);
struct Plain(u32);

impl Money {
    fn cents(&self) -> u32 {
        self.0
    }
}
impl Plain {
    fn to_string(&self) -> String {
        self.0.to_string()
    }
}
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// fn to_string(&self) in a comment
const NOTE: &str = "fn to_string(&self) -> String";
