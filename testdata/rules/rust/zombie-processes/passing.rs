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

struct KillOnDrop(Child);

struct Guard {
    child: Child,
}

struct Holder {
    child: Option<Child>,
    slot: Child,
}

fn moved_into_a_drop_guard() -> std::io::Result<()> {
    let child = Command::new("worker").spawn()?;
    let _guard = KillOnDrop(child);
    Ok(())
}

fn moved_into_a_struct() -> std::io::Result<Guard> {
    let child = Command::new("worker").spawn()?;
    let guard = Guard { child };
    Ok(guard)
}

fn moved_into_a_named_field() -> std::io::Result<Guard> {
    let child = Command::new("worker").spawn()?;
    Ok(Guard { child: child })
}

fn moved_into_an_option() -> std::io::Result<Option<Child>> {
    let child = Command::new("worker").spawn()?;
    let held = Some(child);
    Ok(held)
}

fn returned_in_a_result() -> std::io::Result<Child> {
    let child = Command::new("worker").spawn()?;
    Ok(child)
}

fn returned_early(fail: bool) -> std::io::Result<Child> {
    let child = Command::new("worker").spawn()?;
    if fail {
        return Ok(child);
    }
    Ok(child)
}

impl Holder {
    fn start(&mut self) -> std::io::Result<()> {
        let child = Command::new("worker").spawn()?;
        self.slot = child;
        Ok(())
    }

    fn start_optional(&mut self) -> std::io::Result<()> {
        let child = Command::new("worker").spawn()?;
        self.child = Some(child);
        Ok(())
    }

    fn start_boxed(&mut self) -> std::io::Result<()> {
        let mut child = Command::new("worker").spawn()?;
        let output = child.stdout.take();
        self.child = Some(child);
        drop(output);
        Ok(())
    }
}

fn pushed_to_a_field(holder: &mut Vec<Child>) {
    let child = Command::new("worker").spawn().unwrap();
    holder.push(child);
}

fn inserted(map: &mut std::collections::HashMap<u32, Child>) {
    let child = Command::new("worker").spawn().unwrap();
    map.insert(child.id(), child);
}

async fn killed_when_dropped() -> std::io::Result<()> {
    let child = tokio::process::Command::new("worker").kill_on_drop(true).spawn()?;
    let _ = child.id();
    Ok(())
}

async fn killed_when_dropped_with_arguments() -> std::io::Result<()> {
    let mut child = tokio::process::Command::new("worker")
        .arg("--fast")
        .kill_on_drop(true)
        .spawn()
        .expect("start");
    let _ = child.stdin.take();
    Ok(())
}

async fn configured_apart() -> std::io::Result<()> {
    let mut command = tokio::process::Command::new("worker");
    command.kill_on_drop(true);
    let child = command.spawn()?;
    let _ = child.id();
    Ok(())
}
