pub trait Shape {
    fn area(&self) -> u32;
}

pub struct Square;

impl Shape for Square {
    fn area(&self) -> u32 {
        self.area()
    }
}

pub struct Name(String);

impl From<String> for Name {
    fn from(s: String) -> Self {
        Self::from(s)
    }
}

impl From<char> for Name {
    fn from(mut c: char) -> Self {
        return Self::from(c);
    }
}

pub trait Convert<T> {
    fn convert(&self, value: T) -> u32 {
        self.convert(value)
    }
}
