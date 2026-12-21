use std::process::Command;

fn run_and_forget() {
    let child = Command::new("worker").spawn().unwrap();
    let _ = child.id();
}

fn run_mut() {
    let mut child = Command::new("worker").arg("--fast").spawn().expect("start");
    let _ = child.stdin.take();
}

async fn dropped_without_kill() -> std::io::Result<()> {
    let child = tokio::process::Command::new("worker").kill_on_drop(false).spawn()?;
    let _ = child.id();
    Ok(())
}

fn moved_nowhere(registry: &mut Vec<u32>) -> std::io::Result<()> {
    let child = Command::new("worker").spawn()?;
    registry.push(child.id());
    Ok(())
}

fn waits_here() {
    let mut child = Command::new("worker").spawn().unwrap();
    child.wait().unwrap();
}

fn leaks_next_to_a_wait() {
    let child = Command::new("worker").spawn().unwrap();
    let _ = child.id();
}

fn leaks_a_different_child(guard: &mut Vec<u32>) {
    let first = Command::new("worker").spawn().unwrap();
    let second = Command::new("worker").spawn().unwrap();
    guard.push(second.id());
    drop(first);
}
