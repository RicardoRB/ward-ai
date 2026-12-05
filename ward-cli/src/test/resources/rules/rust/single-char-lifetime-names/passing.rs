pub fn first<'_a>(x: &'_a u8) -> &'_a u8 {
    x
}

pub fn second(x: &'static u8) -> &'static u8 {
    x
}

pub struct Third<'one>(&'one u8);
