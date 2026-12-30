use rand::rngs::SmallRng;
use rand::SeedableRng;

fn token() -> u64 {
    let mut rng = SmallRng::seed_from_u64(7);
    rng.next_u64()
}

fn code() -> u32 {
    fastrand::u32(..)
}

fn overwritable(dir: &Path) -> std::io::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create(true).open(&path)
}

fn kept_as_secret(dir: &Path, store: &mut Store) -> std::io::Result<File> {
    let mut token = String::new();
    token.push(fastrand::alphanumeric());
    store.remember(&token);
    let path = dir.join(token);
    OpenOptions::new().write(true).create_new(true).open(&path)
}

fn password() -> String {
    let mut secret = String::new();
    secret.push(fastrand::alphanumeric());
    secret
}

fn other_file(dir: &Path, fixed: &Path) -> std::io::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let lock = OpenOptions::new().create_new(true).open(fixed)?;
    File::create(&path)
}
