use std::process::{Child, Command};

mod holders;

use holders::Reaping;

pub struct Shared {
    pub child: Child,
    pub tries: u32,
}

impl Shared {
    fn stop(&mut self) {
        let _ = self.child.wait();
    }
}

fn holder_with_a_drop_of_another_file() -> std::io::Result<()> {
    let child = Command::new("z").spawn()?;
    let _held = Reaping { child };
    let _other = Reaping { child: Command::new("z").spawn()? };
    Ok(())
}

fn holder_waited() -> std::io::Result<()> {
    let mut held = Shared { child: Command::new("z").spawn()?, tries: 1 };
    held.child.wait()?;
    Ok(())
}

fn holder_stopped_by_its_method() -> std::io::Result<()> {
    let mut held = Shared { child: Command::new("z").spawn()?, tries: 1 };
    held.stop();
    Ok(())
}

fn holder_returned() -> std::io::Result<Shared> {
    let held = Shared { child: Command::new("z").spawn()?, tries: 1 };
    Ok(held)
}

fn literal_returned() -> std::io::Result<Shared> {
    Ok(Shared { child: Command::new("z").spawn()?, tries: 1 })
}

fn holder_passed_on(keep: fn(Shared)) -> std::io::Result<()> {
    let held = Shared { child: Command::new("z").spawn()?, tries: 1 };
    keep(held);
    Ok(())
}

fn child_lent(wait: fn(&mut Child)) -> std::io::Result<()> {
    let mut held = Shared { child: Command::new("z").spawn()?, tries: 1 };
    wait(&mut held.child);
    Ok(())
}

fn command_in_a_variable_waited() -> std::io::Result<()> {
    let mut command = Command::new("z");
    let mut child = command.spawn()?;
    child.wait()?;
    command.spawn()?.wait()?;
    Ok(())
}

async fn killed_when_the_command_says_so() -> std::io::Result<()> {
    let mut command = tokio::process::Command::new("z");
    command.kill_on_drop(true);
    command.spawn()?;
    _ = command.spawn()?;
    Ok(())
}

async fn command_configured_elsewhere(configure: fn(&mut tokio::process::Command)) -> std::io::Result<()> {
    let mut command = tokio::process::Command::new("z");
    configure(&mut command);
    command.spawn()?;
    Ok(())
}

struct Pool;

impl Pool {
    fn spawn(&self) -> Result<(), ()> {
        Ok(())
    }
}

fn not_a_command() -> Result<(), ()> {
    let pool = Pool;
    pool.spawn()?;
    _ = pool.spawn();
    Ok(())
}
