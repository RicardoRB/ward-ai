use std::process::Command;

fn main() {
    let count = std::env::args().nth(1).unwrap().parse::<u32>().unwrap();
    Command::new("head").arg("-n").arg(count.to_string()).status().unwrap();
    Command::new("ls").arg("-l").status().unwrap();
}

fn fixed() {
    let name = String::from("report");
    Command::new("cat").arg(name).status().unwrap();
}

struct Shot {
    dir: String,
}

fn shot() -> Result<Shot, String> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if dir.is_empty() {
        return Err(format!("{dir}"));
    }
    Ok(Shot { dir: "camera".to_owned() })
}

fn written() -> Result<String, String> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if dir.is_empty() {
        return Err(dir);
    }
    return Err(format!("{dir}"));
}

fn named() -> Result<String, String> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if dir.is_empty() {
        return Result::Err(dir);
    }
    Ok("camera".to_owned())
}

fn takes_success() -> Result<(), String> {
    let first = shot()?;
    Command::new(first.dir);
    if let Ok(second) = shot() {
        Command::new(second.dir);
    }
    let Ok(third) = shot() else {
        return Ok(());
    };
    Command::new(third.dir);
    match shot() {
        Ok(fourth) => {
            Command::new(fourth.dir);
        }
        Err(_) => {}
    }
    Command::new(shot().unwrap().dir);
    Command::new(shot().expect("shot").dir);
    let mapped = named().map_err(|reason| reason.len())?;
    Command::new(mapped);
    Command::new(written().unwrap_or_default());
    if let Some(program) = named().ok() {
        Command::new(program);
    }
    Ok(())
}

fn takes_stored() -> Result<(), String> {
    let first = shot();
    Command::new(first?.dir);
    let second = named();
    Command::new(second.map_err(|reason| reason.len())?);
    let third = named();
    if let Ok(program) = third {
        Command::new(program);
    }
    let fourth = written();
    Command::new(fourth.unwrap_or_default());
    Ok(())
}

fn discarded() {
    std::env::var("NAME").unwrap_or_default();
}

fn unit_tail() -> () {
    std::env::var("NAME").ok();
}

fn number() -> u32 {
    std::env::var("NAME").unwrap_or_default().parse::<u32>().unwrap_or(0)
}

fn fixed_branches(count: u8) -> String {
    match count {
        0 => "ls".to_owned(),
        _ => {
            let name = std::env::var("NAME").unwrap_or_default();
            "pwd".to_owned()
        }
    }
}

fn keeps_own_return() -> String {
    let shout = || std::env::var("NAME").unwrap_or_default();
    fn inner() -> String {
        std::env::var("NAME").unwrap_or_default()
    }
    "ls".to_owned()
}

fn last_of_error() -> Result<String, String> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if dir.is_empty() {
        Err(dir)
    } else {
        Ok("camera".to_owned())
    }
}

fn takes_clean_values() -> Result<(), String> {
    Command::new(number().to_string());
    Command::new(fixed_branches(1));
    Command::new(keeps_own_return());
    Command::new(last_of_error()?);
    match last_of_error() {
        Ok(program) => {
            Command::new(program);
        }
        Err(_) => {}
    }
    match named() {
        Ok(program) => {
            Command::new(program);
        }
        Err(reason) => {
            eprintln!("{reason}");
        }
    }
    let stored = shot();
    match stored {
        Ok(found) => {
            Command::new(found.dir);
        }
        Err(_) => {}
    }
    let chosen = match named() {
        Ok(found) => found,
        Err(_) => return Ok(()),
    };
    Command::new(chosen);
    match std::env::var("NAME") {
        Ok(found) => {
            let count: u32 = found.parse().unwrap_or(0);
            Command::new(count.to_string());
        }
        Err(_) => {}
    }
    Ok(())
}

fn read_only() -> Result<String, String> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if dir.is_empty() {
        return Err("no directory".to_owned());
    }
    Ok(dir)
}

fn wrapped_value() -> Result<String, String> {
    read_only()
}

fn returned_value() -> Result<String, String> {
    return read_only();
}

fn wrapped_reason() -> Result<String, String> {
    last_of_error()
}

fn returned_reason() -> Result<String, String> {
    return last_of_error();
}

fn takes_errors_of_success() {
    Command::new(read_only().unwrap_err());
    Command::new(read_only().expect_err("error"));
    Command::new(read_only().err().unwrap_or_default());
    Command::new(wrapped_value().unwrap_err());
    Command::new(returned_value().unwrap_err());
    if let Err(reason) = read_only() {
        Command::new(reason);
    }
    match read_only() {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
    let kept = read_only();
    Command::new(kept.unwrap_err());
}

fn takes_values_of_errors() -> Result<(), String> {
    Command::new(wrapped_reason()?);
    Command::new(returned_reason()?);
    Ok(())
}

fn takes_stored_halves() {
    let first = read_only();
    match first {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
    let second = last_of_error();
    match second {
        Ok(found) => {
            Command::new(found);
        }
        Err(reason) => {
            eprintln!("{reason}");
        }
    }
}

fn takes_clean_assigned() {
    let mut chosen = std::env::var("NAME").unwrap_or_default();
    chosen = match read_only() {
        Ok(_) => "ls".to_owned(),
        Err(_) => "pwd".to_owned(),
    };
    Command::new(chosen);
}

fn counted() -> String {
    loop {
        let name = std::env::var("NAME").unwrap_or_default();
        loop {
            break name.len();
        };
        break "ls".to_owned();
    }
}

fn takes_looped() {
    Command::new(counted());
    let picked = loop {
        break "ls".to_owned();
    };
    Command::new(picked);
}

fn takes_borrowed_halves() {
    let first = read_only();
    match &first {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
    let mut second = read_only();
    match &mut second {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
    let third = read_only();
    match third.as_deref() {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
    let fourth = read_only();
    if let Err(reason) = &fourth {
        Command::new(reason);
    }
    let fifth = read_only();
    let Err(reason) = fifth.as_ref() else { return };
    Command::new(reason);
}

fn mapped_value() -> Result<String, String> {
    read_only().map_err(|_| "no".to_owned())
}

fn kept_value() -> Result<String, String> {
    let kept = read_only();
    kept
}

fn kept_and_returned() -> Result<String, String> {
    let kept = read_only();
    return kept;
}

fn propagated_value() -> Result<String, String> {
    let kept = read_only();
    Ok(kept?)
}

fn takes_adapted_errors() {
    Command::new(mapped_value().unwrap_err());
    Command::new(kept_value().unwrap_err());
    Command::new(kept_and_returned().unwrap_err());
    Command::new(propagated_value().unwrap_err());
    match read_only().map(|_| 1) {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
}

fn takes_checked_value() {
    let given = std::env::var("NAME").ok();
    if given.as_deref() != Some("ls") {
        return;
    }
    match given {
        Some(program) => {
            Command::new(program);
        }
        None => {}
    }
}

fn takes_rewritten_result() {
    let mut kept = read_only();
    if kept.is_ok() {
        kept = read_only();
    }
    match kept {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
}

fn takes_value_of_unwritten_result() {
    let mut kept = last_of_error();
    match kept {
        Ok(found) => {
            Command::new(found);
        }
        Err(_) => {}
    }
}

fn takes_tuple_of_results() {
    match (read_only(), last_of_error()) {
        (Err(reason), Ok(found)) => {
            Command::new(reason);
            Command::new(found);
        }
        _ => {}
    }
}

fn takes_file_errors() {
    let path = std::env::var("NAME").unwrap_or_default();
    match std::fs::read_to_string(path) {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason.to_string());
        }
    }
}
