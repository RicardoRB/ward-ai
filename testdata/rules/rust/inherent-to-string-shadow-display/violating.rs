use std::fmt;

struct Money(u32);

impl Money {
    fn to_string(&self) -> String {
        format!("{} cents", self.0)
    }
}
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
