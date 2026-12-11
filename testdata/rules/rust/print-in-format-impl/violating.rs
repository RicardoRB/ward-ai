use std::fmt;

struct Point(u8);

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        println!("{}", self.0);
        eprint!("{}", self.0);
        Ok(())
    }
}
