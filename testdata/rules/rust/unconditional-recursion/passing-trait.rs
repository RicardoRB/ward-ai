pub trait Wait {
    fn id(&self) -> u32;
}

// The type is declared elsewhere, so `self.id()` may be one of its own methods.
impl Wait for StdChild {
    fn id(&self) -> u32 {
        self.id()
    }
}

pub struct Signal;

impl Signal {
    pub fn poll(&self) -> u32 {
        1
    }
}

pub trait Stream {
    fn poll(&self) -> u32;
}

// The inherent `poll` of the type is the one that the call reaches.
impl Stream for Signal {
    fn poll(&self) -> u32 {
        self.poll()
    }
}

pub struct Name(String);

// Another impl of `From` takes the `String`, so the call is not the method it stands in.
impl From<String> for Name {
    fn from(s: String) -> Self {
        Name(s)
    }
}

impl From<&str> for Name {
    fn from(s: &str) -> Self {
        Self::from(s.to_owned())
    }
}

impl From<char> for Name {
    fn from(c: char) -> Self {
        Self::from(c.to_string())
    }
}

impl From<u32> for Name {
    fn from(n: u32) -> Self {
        Self::from(format!("{n}"))
    }
}

pub struct Meters(f64);

impl PartialEq<f64> for Meters {
    fn eq(&self, other: &f64) -> bool {
        self.eq(&Meters(*other))
    }
}

impl PartialEq<Meters> for Meters {
    fn eq(&self, other: &Meters) -> bool {
        self.0 == other.0
    }
}

pub trait Convert<T> {
    fn convert(&self, value: T) -> u32;

    fn convert_text(&self, value: &str) -> u32 {
        self.convert(value.len())
    }
}
