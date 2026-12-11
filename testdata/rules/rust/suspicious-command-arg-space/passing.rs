use std::process::Command;

fn run(path: &str) {
    let mut command = Command::new("ls");
    command.arg("-l").arg("-a");
    command.arg("--sort").arg("name");
    command.arg("--sort=name");
    command.arg("my file");
    command.arg(path);
    let text = "-l -a";
    // command.arg("-l -a");
    command.arg(text);
}
