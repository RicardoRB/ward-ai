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
