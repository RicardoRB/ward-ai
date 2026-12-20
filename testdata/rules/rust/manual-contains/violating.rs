fn has(values: &[u32], wanted: &u32) -> (bool, bool) {
    let a = values.iter().any(|v| v == wanted);
    let b = values.iter().any(|v| wanted == v);
    (a, b)
}

fn names_have(names: &Vec<String>, wanted: &String) -> bool {
    names.iter().any(|k| k == wanted)
}

fn owned_names_have(names: Vec<String>, wanted: String) -> bool {
    names.iter().any(|k| k == &wanted)
}

fn names_have_reversed(names: &[String], wanted: &String) -> bool {
    names.iter().any(|k| wanted == k)
}
