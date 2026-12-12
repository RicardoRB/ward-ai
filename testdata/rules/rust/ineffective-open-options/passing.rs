use std::fs::OpenOptions;

fn open(path: &str) -> std::io::Result<std::fs::File> {
    let _ = OpenOptions::new().append(true).open(path)?;
    let _ = OpenOptions::new().write(true).append(false).open(path)?;
    let text = "OpenOptions::new().write(true).append(true).open(path)";
    // OpenOptions::new().write(true).append(true).open(path)
    let _ = text;
    OpenOptions::new().write(true).open(path)
}
