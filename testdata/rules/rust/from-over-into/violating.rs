struct Celsius(f64);
struct Kelvin(f64);

impl Into<Kelvin> for Celsius {
    fn into(self) -> Kelvin {
        Kelvin(self.0 + 273.15)
    }
}
