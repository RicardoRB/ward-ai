use std::process::Command;

fn run() {
    let mut command = Command::new("ls");
    command.arg("-l -a");
    command.arg("--sort name");
}
