fn call(name: String) {
    take(std::slice::from_ref(&name));
}

fn two(first: String, second: String) {
    take(&[first.clone(), second.clone()]);
}

fn owned(name: String) {
    take(&[name]);
}

fn notes() {
    let note = "take(&[name.clone()]);";
    // take(&[name.clone()]);
    let _ = note;
}
