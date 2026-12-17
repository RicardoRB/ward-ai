use std::fs::OpenOptions;

fn open(path: &str) -> std::io::Result<std::fs::File> {
    let _ = OpenOptions::new().append(true).create(true).open(path)?;
    let _ = OpenOptions::new().write(true).create(true).truncate(true).open(path)?;
    let _ = OpenOptions::new().write(true).create_new(true).open(path)?;
    let text = "OpenOptions::new().create(true).open(path)";
    // OpenOptions::new().create(true).open(path)
    let _ = text;
    OpenOptions::new().read(true).open(path)
}
