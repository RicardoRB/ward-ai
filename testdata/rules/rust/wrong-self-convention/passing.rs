struct Name(String);

impl Name {
    fn from_text(other: &str) -> Name {
        Name(other.to_owned())
    }

    fn into_text(self) -> String {
        self.0
    }

    fn as_text(&self) -> &str {
        &self.0
    }

    fn to_text(&self) -> String {
        self.0.clone()
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn plain(self) -> String {
        self.0
    }
}

trait Convert {
    fn into_text(&self) -> String;
}

impl Convert for Name {
    fn into_text(&self) -> String {
        self.0.clone()
    }
}

fn text() -> &'static str {
    // fn as_text(self) -> String
    "fn as_text(self) -> String"
}

#[derive(Clone, Copy)]
struct Meters(u32);

impl Meters {
    fn to_feet(self) -> u32 {
        self.0 * 3
    }
}

struct Seconds(u32);

impl Clone for Seconds {
    fn clone(&self) -> Self {
        *self
    }
}

impl Copy for Seconds {}

impl Seconds {
    fn to_minutes(self) -> u32 {
        self.0 / 60
    }
}

#[derive(Clone, Copy)]
struct Flags(u8);

impl Flags {
    fn is_empty(self) -> bool {
        self.0 == 0
    }

    fn to_bits(self) -> u8 {
        self.0
    }
}

// Another file declares the type, so it may be `Copy`.
impl Elsewhere {
    fn is_ready(self) -> bool {
        true
    }

    fn to_raw(self) -> u8 {
        0
    }
}
