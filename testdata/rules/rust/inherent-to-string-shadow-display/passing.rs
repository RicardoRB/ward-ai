use std::fmt;

mod mine {
    pub trait Display {
        fn show(&self) -> u8;
    }
}

struct Plain(u32);
struct Local(u32);
struct Numbered(u32);
struct Shown(u32);

impl Plain {
    fn to_string(&self) -> String {
        self.0.to_string()
    }
}

impl Local {
    fn to_string(&self) -> String {
        String::new()
    }
}
impl mine::Display for Local {
    fn show(&self) -> u8 {
        1
    }
}

impl Numbered {
    fn to_string(&self, radix: u32) -> String {
        format!("{}:{radix}", self.0)
    }
    fn render(&self) -> String {
        String::new()
    }
}
impl fmt::Display for Numbered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Shown {
    fn to_string(&self) -> usize {
        self.0 as usize
    }
}
impl fmt::Display for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// fn to_string(&self) in a comment
const NOTE: &str = "fn to_string(&self) -> String";
