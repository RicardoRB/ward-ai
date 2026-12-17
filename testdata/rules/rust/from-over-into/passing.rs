struct Celsius(f64);
struct Kelvin(f64);

impl From<Celsius> for Kelvin {
    fn from(value: Celsius) -> Self {
        Kelvin(value.0 + 273.15)
    }
}

fn convert(value: Celsius) -> Kelvin {
    value.into()
}

fn text() -> &'static str {
    "impl Into<Kelvin> for Celsius {}"
}
// impl Into<Kelvin> for Celsius {}
