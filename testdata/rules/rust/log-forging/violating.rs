fn run() {
    let user = std::env::args().nth(1).unwrap();
    log::info!("login by {}", user);
    let note = std::env::var("NOTE").unwrap();
    tracing::warn!("note {note}");
    let who = std::env::args().nth(2).unwrap();
    tracing::error!(user = %who, "failed");
}

fn written_with_display() {
    let user = std::env::args().nth(1).unwrap();
    info!("{}", user);
    info!("{user}");
    info!("{0}", user);
    info!("{n}", n = user);
    info!("{:>10}", user);
    info!("{:?} then {}", user, user);
    info!("{0:?} {0}", user);
    info!("{user:?} {user}");
    info!("{n:?} {}", n = user);
    info!("{:?} {}", "fixed", user);
    info!("{} {:?}", user, "fixed");
    info!("{:>2$} {:?}", user, "fixed", 8);
    info!("{:.*} {:?}", 3, user, "fixed");
    info!("{:?} {:w$}", "fixed", user, w = 8);
    info!("{{:?}} {}", user);
    info!("{{user:?}} {user}");
    info!("\u{7b}:?}} {}", user);
    info!(target: "x", "{} {:?}", user, "fixed");
    info!("{}", user.trim());
    info!("{}", format!("<{user}>"));
}

fn fields_written_with_display() {
    let user = std::env::args().nth(1).unwrap();
    tracing::info!(%user, "login");
    tracing::info!(who = %user, "login");
    tracing::info!(who = user, "login");
    tracing::info!(?user, "login by {}", user);
    log::info!(user:%; "login");
    log::info!(who = user; "login");
    log::info!(who:display = user; "login");
    log::info!(user:?; "login by {user}");
    log::info!(target: "auth", "login by {}", user);
}

fn texts_made_with_display() {
    let user = std::env::args().nth(1).unwrap();
    let both = format!("{user:?} {user}");
    info!("{both}");
    let plain = format!("{:?} {}", "fixed", user);
    info!("{plain}");
    let joined = format!("{:?}", "fixed") + &user;
    info!("{joined}");
    let echoed = format!("{:?}", echo(user.clone()));
}

fn echo(text: String) -> String {
    info!("{text}");
    text
}

struct Raw(String);

impl std::fmt::Debug for Raw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn errors_bound_by_a_pattern() {
    let user = std::env::args().nth(1).unwrap();
    if let Err(e) = check(&user) {
        log::error!("{e:?}");
    }
    match check(&user) {
        Err(failed) => tracing::error!(?failed, "failed"),
        Ok(_) => {}
    }
    let Err(left) = check(&user) else { return };
    log::error!(left:?; "failed");
}

fn errors_made_here() {
    let user = std::env::args().nth(1).unwrap();
    let bad = anyhow!("bad {}", user);
    error!("{bad:?}");
    let typed: MyError = make(&user);
    error!("{:?}", typed);
    let built = MyError::new(&user);
    error!("{built:?}");
    let literal = crate::ParseReport { text: user.clone() };
    error!("{literal:?}");
    let raw = Raw(user.clone());
    error!("{raw:?}");
    error!("{:?}", Raw(user.clone()));
    error!("{:?}", anyhow::anyhow!("bad {}", user));
    let text = format!("{bad:?}");
    error!("{text}");
}

fn check(user: &str) -> Result<(), String> {
    Err(std::env::var(user).unwrap())
}

fn reads_its_error() {
    let report: Report = std::env::args().nth(1).unwrap().into();
    error!("{report:?}");
}
