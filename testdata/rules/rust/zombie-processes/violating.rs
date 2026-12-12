use std::process::Command;

fn run_and_forget() {
    let child = Command::new("worker").spawn().unwrap();
    let _ = child.id();
}

fn run_mut() {
    let mut child = Command::new("worker").arg("--fast").spawn().expect("start");
    let _ = child.stdin.take();
}
