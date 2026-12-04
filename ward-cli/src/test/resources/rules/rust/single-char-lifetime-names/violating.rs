pub fn first<'a>(x: &'a u8) -> &'a u8 {
    x
}

pub struct Second<'b>(&'b u8);
