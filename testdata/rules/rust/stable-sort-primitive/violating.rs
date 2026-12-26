pub fn numbers(mut values: Vec<u32>) -> Vec<u32> {
    values.sort();
    values
}

pub fn letters(values: &mut [char]) {
    values.sort();
}

pub fn words(mut values: [&str; 3]) -> [&str; 3] {
    values.sort();
    values
}
