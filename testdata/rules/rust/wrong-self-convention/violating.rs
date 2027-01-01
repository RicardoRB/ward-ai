struct Name(String);

impl Name {
    fn from_text(&self, other: &str) -> Name {
        Name(other.to_owned())
    }

    fn into_text(&self) -> String {
        self.0.clone()
    }

    fn as_text(self) -> String {
        self.0
    }

    fn to_text(self) -> String {
        self.0
    }
}

#[derive(Clone, Copy)]
struct Meters(u32);

impl Meters {
    fn as_feet(self) -> u32 {
        self.0 * 3
    }
}

#[derive(Clone)]
struct Label(String);

impl Label {
    fn to_upper(self) -> String {
        self.0.to_uppercase()
    }
}

mod other {
    pub struct Meters(u32);

    impl Meters {
        fn to_yards(self) -> u32 {
            self.0
        }
    }
}

struct Owned(String);

impl Owned {
    fn is_blank(self) -> bool {
        self.0.is_empty()
    }
}

mod nested {
    pub struct Buffer(Vec<u8>);
}

impl nested::Buffer {
    fn to_bytes(self) -> Vec<u8> {
        self.0
    }
}

mod from_below {
    use super::Label;

    impl Label {
        fn is_blank(self) -> bool {
            self.0.is_empty()
        }
    }

    impl super::Label {
        fn to_owned_text(self) -> String {
            self.0
        }
    }
}

struct Label(String);
