fn shadow(value: u32) -> u32 {
    let value = value;
    value + 1
}

fn counted(total: u32) {
    let step = 2;
    {
        let total = total;
        let step = step;
    }
}

fn again(name: String) {
    {
        let name = name.clone();
        let name = name;
    }
}

fn in_loop(names: Vec<String>) {
    for name in names {
        let name = name;
    }
}
