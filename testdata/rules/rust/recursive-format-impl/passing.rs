use std::fmt;

#[derive(Debug)]
struct Point(u8);

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)?;
        write!(f, "{:?}", self)
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self)
    }
}

fn show(point: &Point) -> String {
    let text = "write!(f, \"{}\", self)";
    // write!(f, "{}", self)
    let _ = text;
    point.to_string()
}
