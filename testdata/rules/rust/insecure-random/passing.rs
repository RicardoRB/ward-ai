use rand::rngs::OsRng;

fn token() -> u64 {
    let mut rng = OsRng;
    rng.next_u64()
}

fn other() -> u32 {
    rand::random()
}

// SmallRng::seed_from_u64(7) and fastrand::u32(..) in a comment
const NOTE: &str = "SmallRng::seed_from_u64(7) and fastrand::u32(..)";

fn scratch_file(dir: &Path) -> std::io::Result<()> {
    let mut name = String::with_capacity(16);
    name.push_str("tmp_");
    while name.len() < 16 {
        name.push(fastrand::alphanumeric());
    }
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    file.write_all(b"data")
}

fn marker_file(dir: &Path) {
    let mut stem = String::new();
    stem.push(fastrand::alphanumeric());
    let marker = dir.join(&stem);
    let _ = std::fs::File::create_new(&marker);
}

fn returned_with_its_file(dir: &Path) -> anyhow::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => Ok((file, path)),
        Err(e) => Err(e).with_context(|| format!("could not create file: {}", path.display())),
    }
}

fn returned_from_a_loop(dir: &Path) -> anyhow::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    loop {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => break Ok((file, path)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => {
                break Err(e).with_context(|| format!("could not create file: {}", path.display()));
            }
        }
    }
}

fn returned_after_the_question_mark(dir: &Path) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok((file, path))
}

fn named_in_the_error_of_the_call(dir: &Path) -> anyhow::Result<(PathBuf, File)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)
        .with_context(|| format!("could not create {path:?}"))?;
    return Ok((path, file));
}

fn mapped_to_a_message(dir: &Path) -> Result<File, String> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = File::create_new(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(file)
}

fn bailed_with_the_path(dir: &Path) -> anyhow::Result<()> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => Ok(()),
        Err(e) => bail!("{}: {e}", path.display()),
    }
}

fn with_comments(dir: &Path) -> std::io::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric()); // random suffix
    // The path of the scratch file.
    let path = dir.join(name); // below the directory
    File::create_new(&path)
}

fn wrapped_in_an_io_error(dir: &Path) -> std::io::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create_new(&path).map_err(|e| io::Error::new(e.kind(), format!("{path:?}")))
}

fn used_before_it_is_returned(dir: &Path) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    file.write_all(b"data")?;
    lock(&mut file, 1)?;
    file.sync_all()?;
    Ok((file, path))
}
