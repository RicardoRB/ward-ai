fn walk(values: &Vec<u32>, names: &mut Vec<String>) {
    for value in (&values).into_iter() {
        let _ = value;
    }
    for name in (&mut names).into_iter() {
        name.clear();
    }
}
