#[derive(Default)]
pub struct Marker;

#[derive(Default)]
pub struct Data {
    value: u32,
}

pub struct Manual;

impl Default for Manual {
    fn default() -> Self {
        Manual
    }
}

pub fn build() -> (Marker, Data, Manual, &'static str) {
    // Marker::default()
    (Marker, Data::default(), Manual::default(), "Marker::default()")
}
