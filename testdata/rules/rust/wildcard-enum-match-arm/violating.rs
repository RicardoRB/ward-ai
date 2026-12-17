pub enum Light {
    Red,
    Green,
    Amber,
}

pub enum Shape {
    Circle(u32),
    Square(u32),
}

pub fn go(light: Light) -> bool {
    match light {
        Light::Green => true,
        _ => false,
    }
}

pub fn size(shape: Shape) -> u32 {
    match shape {
        Shape::Circle(radius) => radius,
        _ => 0,
    }
}
