fn single(value: u32) -> bool {
    value.is_power_of_two()
}

fn pairs(value: u32) -> bool {
    value.count_ones() == 2
}

fn text() -> &'static str {
    "value.count_ones() == 1"
}
// value.count_ones() == 1
