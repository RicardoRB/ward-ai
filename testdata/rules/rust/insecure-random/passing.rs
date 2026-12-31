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
