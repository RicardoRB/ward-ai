fn pick(flag: bool) -> u32 {
    let value = if flag { 2 } else { 1 };
    value
}

fn more_work(flag: bool) -> u32 {
    let mut value = 1;
    if flag {
        value = 2;
        log(value);
    }
    value
}

fn other_name(flag: bool) -> u32 {
    let mut value = 1;
    let mut other = 0;
    if flag {
        value = 2;
    }
    value += other;
    value
}

fn notes() {
    let note = "let mut v = 1; if c { v = 2; }";
    // let mut v = 1; if c { v = 2; }
    let _ = note;
}

fn reads_itself(seed: u32) -> u32 {
    let mut two = seed;
    if two == 0 {
        two = 1;
    }
    two
}

fn extends(prefix: String, extra: Option<String>) -> String {
    let mut text = prefix;
    if let Some(more) = extra {
        text = text + &more;
    }
    text
}

fn message(name: &str, hint: Option<String>) -> String {
    let mut msg = format!("unknown {name}");
    if let Some(extra) = hint {
        msg = format!("{msg}: {extra}");
    }
    msg
}
