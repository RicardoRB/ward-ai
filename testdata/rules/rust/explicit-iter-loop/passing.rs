fn sum(values: &Vec<u32>, other: &mut Vec<u32>) -> u32 {
    let mut total = 0;
    for value in values {
        total += value;
    }
    for value in other.iter().rev() {
        total += value;
    }
    let called = values.iter().count() as u32;
    let text = "for value in values.iter() {}";
    // for value in values.iter() {}
    total + called + text.len() as u32
}
