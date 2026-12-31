use std::process::{Child, Command};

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

struct Holder {
    child: Child,
    tries: u32,
}

struct Tuple(Child);

fn statement() -> std::io::Result<()> {
    Command::new("z").spawn()?;
    Ok(())
}

fn discarded() -> std::io::Result<()> {
    let _ = Command::new("z").arg("-v").spawn()?;
    Ok(())
}

fn ignored_result() {
    Command::new("z").spawn().ok();
}

fn unwrapped_statement() {
    Command::new("z").spawn().expect("start");
}

fn held_and_dropped() -> std::io::Result<()> {
    let child = Command::new("z").spawn()?;
    let holder = Holder { child, tries: 1 };
    Ok(())
}

fn held_in_a_tuple_struct() -> std::io::Result<()> {
    let child = Command::new("z").spawn()?;
    let _guard = Tuple(child);
    Ok(())
}

fn only_its_id_is_printed() -> std::io::Result<()> {
    let child = Command::new("z").spawn()?;
    println!("{} {:?}", child.id(), [child.id()]);
    Ok(())
}

fn killed_without_wait() {
    let mut child = Command::new("z").spawn().unwrap();
    child.kill().unwrap();
}

#[test]
#[should_panic]
fn spawned_before_the_panic() {
    let _ = Command::new("z").spawn();
    panic!("later");
}
