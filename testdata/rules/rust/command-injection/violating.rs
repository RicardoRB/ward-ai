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

fn read() -> Result<String, std::env::VarError> {
    std::env::var("NAME")
}

fn last_value() -> String {
    let name = std::env::var("NAME").unwrap_or_default();
    name
}

fn last_ok() -> Result<String, String> {
    let name = std::env::var("NAME").unwrap_or_default();
    Ok(name)
}

fn last_some() -> Option<String> {
    let name = std::env::var("NAME").unwrap_or_default();
    Some(name)
}

struct Program {
    name: String,
}

fn last_struct() -> Program {
    let name = std::env::var("NAME").unwrap_or_default();
    Program { name }
}

fn last_chain() -> String {
    std::env::var("NAME").unwrap_or_default().trim().to_owned()
}

fn last_if(chosen: bool) -> String {
    if chosen {
        "ls".to_owned()
    } else {
        std::env::var("NAME").unwrap_or_default()
    }
}

fn last_block() -> String {
    let count = 1;
    {
        std::env::var("NAME").unwrap_or_default()
    }
}

fn last_match(count: u8) -> String {
    match count {
        0 => "ls".to_owned(),
        _ => std::env::var("NAME").unwrap_or_default(),
    }
}

fn last_arm_binding() -> String {
    match read() {
        Ok(found) => found,
        Err(_) => "ls".to_owned(),
    }
}

fn takes_last_values() {
    Command::new(last_value());
    Command::new(last_ok().unwrap());
    Command::new(last_some().unwrap());
    Command::new(last_struct().name);
    Command::new(last_chain());
    Command::new(last_if(true));
    Command::new(last_block());
    Command::new(last_match(1));
    Command::new(last_arm_binding());
}

fn takes_arm_values() {
    match std::env::var("NAME") {
        Ok(found) => {
            Command::new(found);
        }
        Err(reason) => {
            Command::new(reason.to_string());
        }
    }
    match read() {
        Ok(found) => Command::new(found),
        Err(_) => Command::new("ls"),
    };
    let chosen = match read() {
        Ok(found) => found,
        Err(_) => return,
    };
    Command::new(chosen);
    let picked = if chosen.is_empty() { "ls".to_owned() } else { std::env::var("NAME").unwrap_or_default() };
    Command::new(picked);
    match failure() {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
}

fn wrapped_success() -> Result<String, String> {
    success()
}

fn returned_success() -> Result<String, String> {
    return success();
}

fn wrapped_failure() -> Result<String, String> {
    failure()
}

fn returned_failure() -> Result<String, String> {
    return failure();
}

fn passes_on() -> Result<String, String> {
    let kept = failure()?;
    Ok(std::env::var("NAME").unwrap_or_default())
}

fn takes_wrapped() -> Result<(), String> {
    Command::new(wrapped_success()?);
    Command::new(returned_success()?);
    Command::new(wrapped_failure().unwrap_err());
    Command::new(returned_failure().unwrap_err());
    Command::new(passes_on().unwrap_err());
    Ok(())
}

fn takes_stored_halves() {
    let first = success();
    match first {
        Ok(found) => {
            Command::new(found);
        }
        Err(reason) => {
            Command::new("ls").arg(reason);
        }
    }
    let second = failure();
    match second {
        Ok(found) => {
            Command::new(found);
        }
        Err(reason) => {
            Command::new(reason);
        }
    }
    let third = success_tail();
    match third {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
}

fn takes_unknown_halves(given: Result<String, String>) {
    match std::env::var("NAME") {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason.to_string());
        }
    }
    Command::new(read().unwrap_err().to_string());
}

fn takes_assigned() {
    let mut chosen = String::new();
    chosen = match read() {
        Ok(found) => found,
        Err(_) => return,
    };
    Command::new(chosen);
}

fn looped() -> String {
    loop {
        break std::env::var("NAME").unwrap_or_default();
    }
}

fn takes_looped() {
    Command::new(looped());
    let picked = loop {
        break std::env::var("NAME").unwrap_or_default();
    };
    Command::new(picked);
    let mut again = String::new();
    again = 'outer: loop {
        loop {
            break 'outer std::env::var("NAME").unwrap_or_default();
        }
    };
    Command::new(again);
}

fn takes_borrowed_failure() {
    let kept = failure();
    match &kept {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
}

fn mapped_failure() -> Result<String, String> {
    failure().map_err(|reason| reason)
}

fn kept_failure() -> Result<String, String> {
    let kept = failure();
    kept
}

fn takes_adapted_failures() {
    Command::new(mapped_failure().unwrap_err());
    Command::new(kept_failure().unwrap_err());
}

fn takes_unchecked_value() {
    let given = std::env::var("NAME").ok();
    match given {
        Some(program) => {
            Command::new(program);
        }
        None => {}
    }
}

fn takes_rewritten_failure() {
    let mut kept = failure();
    if kept.is_ok() {
        kept = failure();
    }
    match kept {
        Ok(_) => {}
        Err(reason) => {
            Command::new(reason);
        }
    }
}

async fn named_by_a_header(headers: HeaderMap) {
    let name = headers.get("x-tool").unwrap().to_str().unwrap();
    Command::new("sh").arg("-c").arg(name).status().unwrap();
}
