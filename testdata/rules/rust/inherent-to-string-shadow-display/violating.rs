use std::fmt;
use std::fmt::Display as Show;

struct Money(u32);
struct Aliased(u32);
struct Wrapper<T>(T);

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

impl Aliased {
    fn to_string(&self) -> String {
        String::new()
    }
}
impl Show for Aliased {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl<T: fmt::Display> Wrapper<T> {
    fn to_string(&self) -> String {
        format!("[{}]", self.0)
    }
}
impl<T: fmt::Display> fmt::Display for Wrapper<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
