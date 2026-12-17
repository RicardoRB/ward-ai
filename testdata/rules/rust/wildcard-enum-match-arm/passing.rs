pub enum Light {
    Red,
    Green,
    Amber,
}

pub fn go(light: Light) -> bool {
    match light {
        Light::Green => true,
        Light::Red | Light::Amber => false,
    }
}

pub fn number(value: u8) -> u8 {
    match value {
        1 => 10,
        _ => 0,
    }
}

pub fn first(value: Option<u8>) -> u8 {
    match value {
        Some(number) => number,
        _ => 0,
    }
}

pub fn text() -> &'static str {
    // match x { A::B => 1, _ => 2 }
    "match x { A::B => 1, _ => 2 }"
}
