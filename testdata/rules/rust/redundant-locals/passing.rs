fn shadow(value: u32) -> u32 {
    let other = value;
    let value: u64 = u64::from(value);
    let mut value = value;
    value += 1;
    let text = "let value = value;";
    // let value = value;
    let _ = (text, other);
    value as u32
}

fn released_early(held: String, lock: Guard) {
    {
        let held = held;
    }
    if ready() {
        let lock = lock;
    }
    rest();
}

fn after_a_closure(values: Vec<String>, item: String) {
    values.iter().map(|item| item.len()).count();
    {
        let item = item;
    }
}

fn after_an_arm(value: Option<String>, name: String) {
    match value {
        Some(name) => drop(name),
        None => {}
    }
    {
        let name = name;
    }
}

fn frozen() {
    let mut name = String::new();
    name.push('a');
    let name = name;
    drop(name);
}
