fn has(values: &[u32], wanted: &u32) -> (bool, bool, bool) {
    let a = values.contains(wanted);
    let b = values.iter().any(|v| v > wanted);
    let c = values.iter().any(|v| v == wanted && *v > 1);
    let text = "values.iter().any(|v| v == wanted)";
    // values.iter().any(|v| v == wanted)
    let _ = text;
    (a, b, c)
}

fn names_have(names: &Vec<String>, wanted: &str) -> bool {
    names.iter().any(|k| k == wanted)
}

fn names_have_reversed(names: Vec<String>, wanted: &str) -> bool {
    names.iter().any(|k| wanted == k)
}

fn names_have_text(names: &[String], wanted: &str) -> bool {
    let text = wanted;
    names.iter().any(|k| k == text)
}

fn names_have_owned(names: &[String], wanted: String) -> bool {
    names.iter().any(|k| *k == wanted)
}

fn borrowed_names_have(names: &[&str], wanted: &str) -> bool {
    names.iter().any(|k| *k == wanted)
}

fn unknown_items(items: &Items, wanted: &u32) -> bool {
    items.iter().any(|k| k == wanted)
}

fn unknown_wanted(values: &[u32], wanted: Wanted) -> bool {
    values.iter().any(|v| v == wanted)
}
