fn sum(values: &Vec<u32>, other: &mut Vec<u32>) -> u32 {
    let mut total = 0;
    for value in values.iter() {
        total += value;
    }
    for value in other.iter_mut() {
        *value += 1;
    }
    total
}
