use std::process::{Child, Command};

mod holders;

use holders::Elsewhere;

pub struct Shared {
    pub child: Child,
    pub tries: u32,
}

struct Pair(Child, u8);

fn public_holder() -> std::io::Result<()> {
    let child = Command::new("z").spawn()?;
    let _held = Shared { child, tries: 1 };
    Ok(())
}

fn holder_of_another_file() -> std::io::Result<()> {
    let child = Command::new("z").spawn()?;
    let _held = Elsewhere { child };
    Ok(())
}

fn holder_named_again() -> std::io::Result<u32> {
    let child = Command::new("z").spawn()?;
    let held = Shared { child, tries: 1 };
    let _ = held.child.id();
    Ok(held.tries)
}

fn spawned_into_a_literal() -> std::io::Result<()> {
    let _held = Shared { child: Command::new("z").spawn()?, tries: 1 };
    Ok(())
}

fn spawned_into_a_statement() -> std::io::Result<()> {
    Shared { child: Command::new("z").spawn()?, tries: 1 };
    let _ = Pair(Command::new("z").spawn()?, 1);
    Ok(())
}

fn command_in_a_variable() -> std::io::Result<()> {
    let mut command = Command::new("z");
    command.arg("-v");
    command.spawn()?;
    Ok(())
}

fn command_in_a_variable_bound() -> std::io::Result<()> {
    let mut command = Command::new("z");
    let child = command.arg("-v").spawn()?;
    let _ = child.id();
    Ok(())
}

fn command_from_outside(command: &mut Command) -> std::io::Result<()> {
    let _ = command.spawn()?;
    Ok(())
}

fn underscore_assigned() -> std::io::Result<()> {
    _ = Command::new("z").spawn()?;
    _ = Command::new("z").spawn();
    Ok(())
}
