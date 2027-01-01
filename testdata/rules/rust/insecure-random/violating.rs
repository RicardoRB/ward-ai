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

fn captured_in_a_literal(dir: &Path) -> std::io::Result<String> {
    let mut token = String::new();
    token.push(fastrand::alphanumeric());
    let path = dir.join(&token);
    OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok(format!("{token}"))
}

fn joined_twice(dir: &Path) {
    let mut token = String::new();
    token.push(fastrand::alphanumeric());
    let path = dir.join(&token);
    let url = base().join(&token);
    send(url);
    OpenOptions::new().write(true).create_new(true).open(&path);
}

fn name_returned(dir: &Path) -> std::io::Result<String> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(&name);
    File::create_new(&path)?;
    Ok(name)
}

fn name_stored(&mut self, dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(&name);
    File::create_new(&path);
    self.last = name;
}

fn path_stored(&mut self, dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create_new(&path);
    self.last = path;
}

fn logged(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create_new(&path);
    log::info!("created {}", path.display());
}

fn sent(dir: &Path, peer: &Peer) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    peer.send(&name);
    let path = dir.join(name);
    File::create_new(&path);
}

fn compared(dir: &Path, given: &str) -> bool {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let same = name == given;
    let path = dir.join(name);
    File::create_new(&path);
    same
}

fn truncated(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create(&path);
}

fn not_anew(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(false).open(&path);
}

fn anew_by_a_variable(dir: &Path, anew: bool) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(anew).open(&path);
}

fn switched_off_again(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().create_new(true).create_new(false).open(&path);
}

fn opened_elsewhere(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    claim(path);
}

fn opened_twice(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create_new(&path);
    File::create(&path);
}

fn a_secret_name(dir: &Path) {
    let mut session_id = String::new();
    session_id.push(fastrand::alphanumeric());
    let path = dir.join(session_id);
    File::create_new(&path);
}

fn a_secret_path(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let key_file = dir.join(name);
    File::create_new(&key_file);
}

fn used_again(dir: &Path, seen: &mut Vec<String>) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(&name);
    File::create_new(&path);
    seen.push(name.clone());
}

fn not_declared_here(dir: &Path, name: &mut String) {
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create_new(&path);
}

fn wrapped_join(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = remember(dir.join(name));
    File::create_new(&path);
}

fn the_path_alone(dir: &Path) -> std::io::Result<PathBuf> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok(path)
}

fn returned_before_the_open(dir: &Path, early: File) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    if ready() {
        return Ok((early, path));
    }
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok((file, path))
}

fn returned_when_the_open_failed(dir: &Path, spare: File) -> (File, PathBuf) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => (file, path),
        Err(_) => (spare, path),
    }
}

fn returned_with_the_result(dir: &Path) -> (std::io::Result<File>, PathBuf) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path);
    (file, path)
}

fn returned_with_another_file(dir: &Path, other: File) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok((other, path))
}

fn the_pair_given_away(dir: &Path, cache: &mut Cache) -> std::io::Result<()> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    cache.insert((file, path));
    Ok(())
}

fn a_copy_of_the_path(dir: &Path) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok((file, path.clone()))
}

fn logged_in_the_error_arm(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => {}
        Err(_) => log::warn!("{}", path.display()),
    }
}

fn given_away_in_the_error_arm(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => {}
        Err(_) => report(&path),
    }
}

fn a_message_that_is_logged(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => {}
        Err(_) => {
            let message = format!("{}", path.display());
            log::warn!("{message}");
        }
    }
}

fn the_error_of_another_call(dir: &Path) -> anyhow::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    flush().with_context(|| format!("{}", path.display()))?;
    Ok(file)
}

fn another_call_in_the_error_arm(dir: &Path) -> anyhow::Result<()> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => Ok(()),
        Err(_) => flush().with_context(|| format!("{}", path.display())),
    }
}

fn an_error_that_is_kept(dir: &Path, errors: &mut Vec<String>) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => {}
        Err(_) => errors.push(format!("{}", path.display())),
    }
}

fn changed_by_its_message(dir: &Path) -> anyhow::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path).with_context(|| format!("{}", remember(&path)))
}

fn given_to_a_function_inside_the_message(dir: &Path) -> anyhow::Result<File> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path).with_context(|| format!("{}", remember(dir, path)))
}

fn captured_with_a_space(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path);
    println!("{name }");
}

fn path_captured_with_a_space(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path);
    let _ = format!("{path:? }");
}

fn raw_name_sent(dir: &Path, peer: &Peer) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path);
    peer.send(r#name);
}

fn raw_path_sent(dir: &Path, peer: &Peer) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&path);
    peer.send(r#path);
}

fn a_secret_passwd(dir: &Path) {
    let mut passwd = String::new();
    passwd.push(fastrand::alphanumeric());
    let path = dir.join(passwd);
    File::create_new(&path);
}

fn a_secret_admin_pwd(dir: &Path) {
    let mut admin_pwd = String::new();
    admin_pwd.push(fastrand::alphanumeric());
    let path = dir.join(admin_pwd);
    File::create_new(&path);
}

fn a_secret_passphrase(dir: &Path) {
    let mut passphrase = String::new();
    passphrase.push(fastrand::alphanumeric());
    let path = dir.join(passphrase);
    File::create_new(&path);
}

fn a_secret_credential(dir: &Path) {
    let mut credential = String::new();
    credential.push(fastrand::alphanumeric());
    let path = dir.join(credential);
    File::create_new(&path);
}

fn a_secret_otp(dir: &Path) {
    let mut otp = String::new();
    otp.push(fastrand::alphanumeric());
    let path = dir.join(otp);
    File::create_new(&path);
}

fn a_secret_auth_part(dir: &Path) {
    let mut auth_part = String::new();
    auth_part.push(fastrand::alphanumeric());
    let path = dir.join(auth_part);
    File::create_new(&path);
}

fn a_secret_jwt_id(dir: &Path) {
    let mut jwt_id = String::new();
    jwt_id.push(fastrand::alphanumeric());
    let path = dir.join(jwt_id);
    File::create_new(&path);
}

fn a_secret_csrf(dir: &Path) {
    let mut csrf = String::new();
    csrf.push(fastrand::alphanumeric());
    let path = dir.join(csrf);
    File::create_new(&path);
}

fn a_secret_cookie(dir: &Path) {
    let mut cookie = String::new();
    cookie.push(fastrand::alphanumeric());
    let path = dir.join(cookie);
    File::create_new(&path);
}

fn a_secret_pin(dir: &Path) {
    let mut pin = String::new();
    pin.push(fastrand::alphanumeric());
    let path = dir.join(pin);
    File::create_new(&path);
}

fn a_secret_salt(dir: &Path) {
    let mut salt = String::new();
    salt.push(fastrand::alphanumeric());
    let path = dir.join(salt);
    File::create_new(&path);
}

fn a_secret_iv_part(dir: &Path) {
    let mut iv_part = String::new();
    iv_part.push(fastrand::alphanumeric());
    let path = dir.join(iv_part);
    File::create_new(&path);
}

fn a_secret_userpin(dir: &Path) {
    let mut userPin = String::new();
    userPin.push(fastrand::alphanumeric());
    let path = dir.join(userPin);
    File::create_new(&path);
}

fn the_file_assigned_again(dir: &Path, other: File, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    file = other;
    Ok((file, path))
}

fn the_file_exchanged(dir: &Path, other: File, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    std::mem::replace(&mut file, other);
    Ok((file, path))
}

fn the_file_unpacked_again(dir: &Path, other: File, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    let (file, _) = source.pair();
    Ok((file, path))
}

fn the_file_bound_by_a_condition(dir: &Path, other: File, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    if let Some(file) = source.find() {
        return Ok((file, path));
    }
    Ok((file, path))
}

fn the_file_bound_by_a_loop(dir: &Path, other: File, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    for file in source.all() {
        return Ok((file, path));
    }
    Ok((file, path))
}

fn the_file_moved_away(dir: &Path, other: File, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    keep(file);
    let file = source.one();
    Ok((file, path))
}

fn another_file_bound_in_the_arm(dir: &Path, source: &Source) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(file) => match source.find() {
            Some(file) => Ok((file, path)),
            None => Err(missing()),
        },
        Err(e) => Err(e),
    }
}

fn more_than_the_pair(dir: &Path) -> std::io::Result<(File, PathBuf, u8)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    Ok((file, path, 1))
}

fn another_file_in_one_branch(dir: &Path, other: File) -> std::io::Result<(File, PathBuf)> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    if ready() {
        return Ok((other, path));
    }
    Ok((file, path))
}

fn opened_in_a_macro(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    quote!(OpenOptions::new().write(true).create_new(true).open(&path));
}

fn opened_by_another_type(dir: &Path) {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    my::File::create_new(&path);
}

fn in_an_error_of_another_type(dir: &Path) -> Result<File, Failure> {
    let mut name = String::new();
    name.push(fastrand::alphanumeric());
    let path = dir.join(name);
    File::create_new(&path).map_err(|_| Failure::new(format!("{path:?}")))
}
