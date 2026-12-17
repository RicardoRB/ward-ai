use std::fmt;

struct Point(u8);

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let text = "println!(\"{}\", self.0)";
        // println!("{}", self.0);
        let _ = text;
        Ok(())
    }
}

impl Point {
    fn show(&self) {
        println!("{}", self.0);
    }
}
