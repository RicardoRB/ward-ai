use std::process::Command;

fn main() {
    let program = std::env::args().nth(1).unwrap();
    Command::new(program).status().unwrap();
    let arg = std::env::var("EXTRA").unwrap();
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(arg);
    shell.status().unwrap();
}

fn forward(value: String) {
    spawn(value);
}

fn spawn(text: String) {
    Command::new("echo").args([text]).status().unwrap();
}

fn entry() {
    forward(std::env::args().nth(2).unwrap());
}

fn success() -> Result<String, String> {
    let name = std::env::var("NAME").unwrap_or_default();
    if name.is_empty() {
        return Err("no name".to_owned());
    }
    return Ok(name);
}

fn success_tail() -> Result<String, String> {
    let name = std::env::var("NAME").unwrap_or_default();
    if name.len() > 8 {
        return Err(name);
    }
    Ok(name)
}

fn kept() -> Result<String, String> {
    let name = std::env::var("NAME").unwrap_or_default();
    let outcome = Ok(name);
    return outcome;
}

fn failure() -> Result<String, String> {
    let name = std::env::var("NAME").unwrap_or_default();
    if name.is_empty() {
        return Err(format!("{name}"));
    }
    Ok("camera".to_owned())
}

fn optional() -> Option<String> {
    let name = std::env::var("NAME").ok()?;
    return Some(name);
}

fn takes_success() -> Result<(), String> {
    Command::new(success()?);
    if let Ok(program) = success_tail() {
        Command::new(program);
    }
    Command::new(kept().unwrap());
    Command::new(optional().unwrap());
    Ok(())
}

fn takes_error() {
    Command::new(failure().unwrap_err());
    if let Err(reason) = failure() {
        Command::new(reason);
    }
}

fn keeps_read_result() {
    let kept = failure();
    Command::new(format!("{kept:?}"));
    Command::new(kept.unwrap());
}

fn takes_stored_success() -> Result<(), String> {
    let outcome = success();
    Command::new(outcome?);
    Ok(())
}

struct Shot {
    dir: String,
}

fn shot() -> Result<Shot, String> {
    let dir = std::env::var("NAME").unwrap_or_default();
    if dir.is_empty() {
        return Err(format!("{dir}"));
    }
    Ok(Shot { dir })
}

fn takes_tainted_struct() -> Result<(), String> {
    let taken = shot()?;
    Command::new(taken.dir);
    Ok(())
}
