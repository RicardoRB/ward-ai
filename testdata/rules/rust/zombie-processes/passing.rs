use std::process::{Child, Command};

fn waited() {
    let mut child = Command::new("worker").spawn().unwrap();
    child.wait().unwrap();
}

fn collected() {
    let child = Command::new("worker").spawn().unwrap();
    let _ = child.wait_with_output();
}

fn handed_back() -> Child {
    let child = Command::new("worker").spawn().unwrap();
    child
}

fn handed_on(registry: &mut Vec<Child>) {
    let child = Command::new("worker").spawn().unwrap();
    registry.push(child);
}

fn other_type() {
    let task = Pool::new().spawn();
    let _ = task;
}

fn text() {
    let note = "let c = Command::new(x).spawn().unwrap();";
    // let c = Command::new(x).spawn().unwrap();
    let _ = note;
}
